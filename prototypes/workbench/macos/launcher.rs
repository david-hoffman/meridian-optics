// Only the temporary probe executable links the AppKit test helper.
fn cancel_sheet(opening: bool, report: bool) -> bool {
    #[cfg(target_os = "macos")]
    {
        unsafe extern "C" {
            fn meridian_cancel_sheet(opening: i32, report: i32) -> i32;
        }
        // SAFETY: The helper takes only two C int flags and checks its thread.
        match unsafe { meridian_cancel_sheet(opening.into(), report.into()) } {
            0 => false,
            1 => true,
            code => panic!("Unexpected AppKit sheet (panels.m check {code})"),
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (opening, report);
        unreachable!("AppKit probe requested outside macOS");
    }
}

fn check_gap(phase: meridian_workbench::probe::GapCheck, report: bool) -> i32 {
    #[cfg(target_os = "macos")]
    {
        unsafe extern "C" {
            fn meridian_check_gap(phase: i32, report: i32) -> i32;
        }
        // SAFETY: Only integer values cross the boundary. The helper checks
        // its thread and holds no objects beyond the call.
        unsafe { meridian_check_gap(phase as i32, report.into()) }
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (phase, report);
        unreachable!("AppKit probe requested outside macOS");
    }
}

fn main() -> eframe::Result {
    meridian_workbench::probe::run(cancel_sheet, check_gap)
}
