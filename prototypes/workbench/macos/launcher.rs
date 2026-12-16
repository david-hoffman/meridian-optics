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

fn main() -> eframe::Result {
    meridian_workbench::probe::run(cancel_sheet)
}
