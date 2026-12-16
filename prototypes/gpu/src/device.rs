//! Native compute resources. No renderer or window-system integration.
use crate::wire::{CAPACITY, Interface, MAX_SURFACES, Slot, VERSION, WORKGROUP};
use std::{
    sync::{Arc, OnceLock, mpsc},
    time::Duration,
};
use wgpu::{Buffer, BufferUsages as U};

const SHADER: &str = include_str!("trace.wgsl");
const TIMEOUT: Duration = Duration::from_secs(20);

fn native(info: &wgpu::AdapterInfo) -> bool {
    let names = format!("{} {} {}", info.name, info.driver, info.driver_info).to_lowercase();
    matches!(
        info.device_type,
        wgpu::DeviceType::IntegratedGpu | wgpu::DeviceType::DiscreteGpu
    ) && !info.name.trim().is_empty()
        && ![
            "llvmpipe",
            "lavapipe",
            "swiftshader",
            "software",
            "virtual",
            "virtio",
            "vmware",
            "simulator",
            "mock",
            "virgl",
            "venus",
            "guest",
            " vm ",
            "vbox",
            "parallels",
        ]
        .iter()
        .any(|id| names.contains(id))
}

pub struct Device {
    pub info: wgpu::AdapterInfo,
    pub native: bool,
    gpu: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::ComputePipeline,
    bind: wgpu::BindGroup,
    params: Buffer,
    geometry: Buffer,
    upload: Buffer,
    output: Buffer,
    download: Buffer,
    cached: Option<(u64, Vec<Interface>)>,
    fault: Arc<OnceLock<String>>,
    nonce: u32,
}

impl Device {
    pub fn open(software_allowed: bool) -> Result<Self, String> {
        let backend = if cfg!(target_os = "macos") {
            wgpu::Backends::METAL
        } else {
            wgpu::Backends::VULKAN
        };
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: backend,
            ..Default::default()
        });
        let adapter = instance
            .enumerate_adapters(backend)
            .into_iter()
            .max_by_key(|a| native(&a.get_info()))
            .ok_or_else(|| format!("no {backend:?} adapter"))?;
        let info = adapter.get_info();
        let real = native(&info);
        if !real && !software_allowed {
            return Err(format!(
                "software or unconfirmed adapter {:?}, pass --software for smoke tests",
                info.name
            ));
        }
        let limits = wgpu::Limits::downlevel_defaults();
        let bytes = (CAPACITY * size_of::<Slot>()) as u64;
        if !adapter
            .get_downlevel_capabilities()
            .flags
            .contains(wgpu::DownlevelFlags::COMPUTE_SHADERS)
            || !limits.check_limits(&adapter.limits())
            || limits.max_compute_invocations_per_workgroup < WORKGROUP
            || limits.max_compute_workgroup_size_x < WORKGROUP
            || limits.max_compute_workgroups_per_dimension < (CAPACITY as u32).div_ceil(WORKGROUP)
            || limits.max_storage_buffers_per_shader_stage < 3
            || limits.max_buffer_size < bytes
            || u64::from(limits.max_storage_buffer_binding_size) < bytes
        {
            return Err("insufficient compute, dispatch or buffer limits".into());
        }

        let (gpu, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            required_limits: limits,
            ..Default::default()
        }))
        .map_err(|e| e.to_string())?;
        let fault = Arc::new(OnceLock::new());
        let lost = fault.clone();
        gpu.set_device_lost_callback(move |reason, message| {
            let _ = lost.set(format!("device loss {reason:?} {message}"));
        });
        let fail = fault.clone();
        gpu.on_uncaptured_error(Arc::new(move |e: wgpu::Error| {
            let _ = fail.set(e.to_string());
        }));

        let pipeline = pipeline(&gpu, SHADER)?;
        let allocate = |label, size, usage| {
            gpu.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        let params = allocate("request", 16, U::UNIFORM | U::COPY_DST);
        let geometry = allocate(
            "interfaces",
            (MAX_SURFACES * size_of::<Interface>()) as u64,
            U::STORAGE | U::COPY_DST,
        );
        let upload = allocate("rays", bytes, U::STORAGE | U::COPY_DST);
        let output = allocate("exits", bytes, U::STORAGE | U::COPY_SRC);
        let download = allocate("readback", bytes, U::MAP_READ | U::COPY_DST);
        if let Some(reason) = fault.get() {
            return Err(reason.clone());
        }
        let layout = pipeline.get_bind_group_layout(0);
        let bind = gpu.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Meridian protocol 1"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: params.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: geometry.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: upload.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: output.as_entire_binding(),
                },
            ],
        });
        let mut device = Self {
            info,
            native: real,
            gpu,
            queue,
            pipeline,
            bind,
            params,
            geometry,
            upload,
            output,
            download,
            cached: None,
            fault,
            nonce: 0,
        };
        device.sentinel()?;
        Ok(device)
    }

    fn healthy(&self) -> Result<(), String> {
        match self.fault.get() {
            None => Ok(()),
            Some(message) => Err(message.clone()),
        }
    }

    pub fn prepare(&mut self, revision: u64, packed: Vec<Interface>) -> Result<(), String> {
        self.healthy()?;
        if self
            .cached
            .as_ref()
            .is_none_or(|(r, data)| *r != revision || *data != packed)
        {
            self.queue
                .write_buffer(&self.geometry, 0, bytemuck::cast_slice(&packed));
            self.cached = Some((revision, packed));
        }
        self.healthy()
    }

    pub fn next_nonce(&self) -> Result<u32, String> {
        self.nonce
            .checked_add(1)
            .ok_or_else(|| "dispatch sequence exhausted".into())
    }

    fn sentinel(&mut self) -> Result<(), String> {
        let nonce = self.next_nonce()?;
        let slots: Vec<_> = (0..67)
            .map(|i| Slot {
                p: [i as f32 + 0.5, -0.25, 13.0, -8.0],
                d: [9.0, 8.0, 7.0, i as f32],
                id: [i, 0xfedcba98, 20, 0xadcdaabb],
                stamp: [VERSION, nonce, i, 0x12345678],
            })
            .collect();
        if self.dispatch(&slots)? != slots {
            return Err("protocol sentinel readback failed".into());
        }
        Ok(())
    }

    pub fn dispatch(&mut self, inputs: &[Slot]) -> Result<Vec<Slot>, String> {
        self.healthy()?;
        if inputs.is_empty() || inputs.len() > CAPACITY {
            return Err("invalid chunk length".into());
        }
        let n = inputs.len() as u32;
        self.nonce = self.next_nonce()?;
        let rows = self.cached.as_ref().map_or(0, |(_, v)| v.len() as u32);
        let bytes = bytemuck::cast_slice(inputs);
        self.queue.write_buffer(
            &self.params,
            0,
            bytemuck::cast_slice(&[n, rows, self.nonce, VERSION]),
        );
        self.queue.write_buffer(&self.upload, 0, bytes);
        let mut encoder = self.gpu.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_compute_pass(&Default::default());
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind, &[]);
            pass.dispatch_workgroups(n.div_ceil(WORKGROUP), 1, 1);
        }
        let count = bytes.len() as u64;
        encoder.copy_buffer_to_buffer(&self.output, 0, &self.download, 0, count);
        let submission = self.queue.submit([encoder.finish()]);
        self.healthy()?;
        let view = self.download.slice(..count);
        let (tx, rx) = mpsc::channel();
        view.map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        self.gpu
            .poll(wgpu::PollType::Wait {
                submission_index: Some(submission),
                timeout: Some(TIMEOUT),
            })
            .map_err(|e| e.to_string())?;
        rx.recv_timeout(TIMEOUT)
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())?;
        let output = view
            .get_mapped_range()
            .chunks_exact(size_of::<Slot>())
            .map(bytemuck::pod_read_unaligned)
            .collect();
        self.download.unmap();
        self.healthy()?;
        Ok(output)
    }
}

fn pipeline(device: &wgpu::Device, source: &str) -> Result<wgpu::ComputePipeline, String> {
    device.push_error_scope(wgpu::ErrorFilter::Validation);
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("trace.wgsl"),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });
    let compute = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("forward rays"),
        layout: None,
        module: &module,
        entry_point: Some("main"),
        compilation_options: Default::default(),
        cache: None,
    });
    match pollster::block_on(device.pop_error_scope()) {
        None => Ok(compute),
        Some(e) => Err(e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn virtual_and_software_devices_do_not_qualify_as_native() {
        let mut info = wgpu::AdapterInfo {
            name: "Apple M3".into(),
            vendor: 0,
            device: 0,
            device_type: wgpu::DeviceType::IntegratedGpu,
            driver: "".into(),
            driver_info: "".into(),
            backend: wgpu::Backend::Metal,
        };
        assert!(native(&info));
        for name in [
            "Apple Paravirtual device",
            "GPU VM",
            "VirtualBox",
            "SwiftShader",
            "",
        ] {
            info.name = name.into();
            assert!(!native(&info));
        }
        info.name = "Unknown".into();
        info.device_type = wgpu::DeviceType::Cpu;
        assert!(!native(&info));
    }

    #[test]
    #[ignore = "requires a Vulkan or Metal adapter, software allowed"]
    fn sentinel_invalid_shader_and_device_loss() {
        use crate::{Job, Probe};
        use meridian_core::{LAUNCH_Z, System, singlet, spot};
        use std::sync::atomic::{AtomicBool, AtomicU64};

        let mut device = Device::open(true).unwrap();
        assert!(pipeline(&device.gpu, "not WGSL").is_err());
        assert!(device.dispatch(&[]).is_err());
        assert!(
            device
                .dispatch(&vec![bytemuck::Zeroable::zeroed(); CAPACITY + 1])
                .is_err()
        );
        device.sentinel().unwrap();
        // Request a real logical-device teardown and observe wgpu's
        // loss callback. This does not simulate physical hot unplug.
        device.gpu.destroy();
        device
            .gpu
            .poll(wgpu::PollType::Wait {
                submission_index: None,
                timeout: Some(TIMEOUT),
            })
            .unwrap();
        assert!(device.healthy().unwrap_err().contains("device loss"));
        let mut probe = Probe(Ok(device));
        let system = System::new(singlet().into()).unwrap();
        let rays = spot::disk(0.005, LAUNCH_Z, 3, 4).unwrap().rays;
        let job = Job {
            revision: 1,
            latest: &AtomicU64::new(1),
            cancel: &AtomicBool::new(false),
        };
        for _ in 0..2 {
            let preview = probe.trace(&job, &system, &rays).unwrap();
            assert_eq!(preview.results, system.trace(&rays));
            assert!(preview.fallback.unwrap().contains("device loss"));
        }
    }
}
