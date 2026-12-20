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

fn history(redo: bool) {
    #[cfg(target_os = "macos")]
    {
        unsafe extern "C" {
            fn meridian_history(redo: i32) -> i32;
        }
        // SAFETY: Only an integer flag crosses the boundary. AppKit verifies
        // the thread and sends events only to the disposable view.
        assert_eq!(unsafe { meridian_history(redo.into()) }, 1);
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = redo;
        unreachable!("AppKit probe requested outside macOS");
    }
}

fn compose(phase: meridian_workbench::probe::Composition) {
    #[cfg(target_os = "macos")]
    {
        unsafe extern "C" {
            fn meridian_compose(phase: i32) -> i32;
        }
        // SAFETY: Only the phase number crosses the boundary. The helper
        // checks the main thread and finds the disposable window itself.
        assert_eq!(unsafe { meridian_compose(phase as i32) }, 1);
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = phase;
        unreachable!("AppKit probe requested outside macOS");
    }
}

fn main() -> eframe::Result {
    meridian_workbench::probe::run(cancel_sheet, check_gap, history, compose)
}
