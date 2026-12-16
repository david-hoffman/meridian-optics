// Linked only to the disposable smoke binary. Restrict inspection and
// cancellation to a visible AppKit sheet belonging to this application.
#import <AppKit/AppKit.h>
#import <dispatch/dispatch.h>
#include <stdio.h>

int meridian_cancel_sheet(int opening, int report) {
    if (![NSThread isMainThread]) return -1;
    @autoreleasepool {
        for (NSWindow *parent in NSApp.windows) {
            NSWindow *sheet = parent.attachedSheet;
            if (report) {
                fprintf(stderr, "AppKit window %s, attached sheet %s\n",
                        NSStringFromClass(parent.class).UTF8String,
                        sheet ? NSStringFromClass(sheet.class).UTF8String : "none");
            }
            if (![sheet isKindOfClass:NSSavePanel.class] || !sheet.isVisible) continue;
            NSSavePanel *panel = (NSSavePanel *)sheet;
            if ([panel isKindOfClass:NSOpenPanel.class] != (opening != 0)) return -2;
            NSString *expected = opening ? @"Open project" : @"Save project as";
            if (![panel.message isEqualToString:expected]) return -3;
            if (opening) {
                NSOpenPanel *picker = (NSOpenPanel *)panel;
                if (!picker.canChooseFiles || picker.canChooseDirectories ||
                    picker.allowsMultipleSelection) return -4;
            } else if (![panel.nameFieldStringValue isEqualToString:@"Meridian"] &&
                       ![panel.nameFieldStringValue isEqualToString:@"Meridian.json"]) {
                return -5;
            }
            // Leave the eframe callback before the AppKit completion handler runs.
            dispatch_async(dispatch_get_main_queue(), ^{
                [panel cancel:nil];
            });
            return 1;
        }
        return 0;
    }
}
