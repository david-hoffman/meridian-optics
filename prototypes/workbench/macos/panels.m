// Linked only to the disposable smoke binary. Inspect only our own windows.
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

// Read only this probe window's own accessibility subtree. Requesting the
// children wakes AccessKit asynchronously, so an empty tree is pending.
// GapCheck uses 0 for the request, 2 for the editor, 1 and 3 for the cell.
int meridian_check_gap(int phase, int report) {
    if (![NSThread isMainThread]) return -1;
    @autoreleasepool {
        for (NSWindow *window in NSApp.windows) {
            if (!window.isVisible || window.attachedSheet ||
                ![window.title isEqualToString:@"Meridian Optics · Workbench smoke"]) continue;
            NSView *view = window.contentView;
            NSMutableArray *todo = [NSMutableArray array];
            NSArray *roots = [view accessibilityChildren];
            if (roots) [todo addObjectsFromArray:roots];
            id<NSAccessibility> gap = nil, editor = nil;
            NSUInteger remaining = 4096, cells = 0;
            while (todo.count) {
                if (todo.count > remaining) return -2;
                --remaining;
                id<NSAccessibility> node = todo.lastObject;
                [todo removeLastObject];
                if ([node.accessibilityRole isEqualToString:NSAccessibilityCellRole]) {
                    ++cells;
                    if ([node.accessibilityTitle isEqualToString:@"Surface 2 · rear · Gap mm"]) {
                        if (gap) return -3;
                        gap = node;
                    }
                } else if ([node.accessibilityRole isEqualToString:NSAccessibilityTextFieldRole] &&
                           [node.accessibilityTitle isEqualToString:@"Row 2   ·   Gap"]) {
                    editor = node;
                }
                NSArray *children = node.accessibilityChildren;
                if (children) [todo addObjectsFromArray:children];
            }
            if (report) {
                fprintf(stderr, "Gap phase %d, cells=%lu gap=%d entry=%d key=%d\n",
                        phase, (unsigned long)cells, gap != nil, editor != nil, window.isKeyWindow);
            }
            if (cells != 8 || !gap) return 0;
            NSString *value = @"49.152542372881356";
            if (![value isEqual:gap.accessibilityValue] ||
                ![[value stringByAppendingString:@". Press Enter to edit"] isEqual:gap.accessibilityHelp]) return -4;
            if (phase == 0) {
                if (![gap isAccessibilitySelectorAllowed:@selector(setAccessibilityFocused:)]) return -5;
                [gap setAccessibilityFocused:YES];
                return 1;
            }
            if ((phase == 2) != (editor != nil)) return 0;
            id<NSAccessibility> target = editor ?: gap;
            if (![value isEqual:target.accessibilityValue]) return -6;
            // Never bring a window forward. Without host focus AccessKit
            // cannot report an OS-focused element, even with local focus.
            if (!window.isKeyWindow) return 2;
            return [target isAccessibilityFocused] &&
                   [view accessibilityFocusedUIElement] == target;
        }
        return 0;
    }
}
