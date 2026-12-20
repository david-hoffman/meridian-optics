// Linked only to the disposable smoke binary. Inspect only our own windows.
#import <AppKit/AppKit.h>
#import <dispatch/dispatch.h>
#include <stdio.h>

// Drive only the disposable view's text client. No change of input source,
// synthesized system keys, pasteboard access or real candidate selection.
int meridian_compose(int phase) {
    if (![NSThread isMainThread] || phase < 0 || phase > 3) return -1;
    @autoreleasepool {
        NSWindow *target = nil;
        for (NSWindow *window in NSApp.windows) {
            if (!window.isVisible || window.attachedSheet ||
                ![window.title isEqualToString:@"Meridian Optics · Workbench smoke"]) continue;
            if (target) return -2;
            target = window;
        }
        NSView *view = target.contentView;
        if (!view || view.window != target ||
            ![view conformsToProtocol:@protocol(NSTextInputClient)]) return -3;
        id<NSTextInputClient> client = (id<NSTextInputClient>)view;
        if ([client hasMarkedText] != (phase == 1 || phase == 3)) return -4;
        dispatch_async(dispatch_get_main_queue(), ^{
            if (!target.isVisible || target.attachedSheet || view.window != target) return;
            const NSRange here = NSMakeRange(NSNotFound, 0);
            if (phase == 1) {
                [client unmarkText];
            } else if (phase == 3) {
                [client insertText:@"光学" replacementRange:here];
            } else {
                NSString *text = phase == 0 ? @"ni hao" : @"guang xue";
                [client setMarkedText:text selectedRange:NSMakeRange(text.length, 0)
                     replacementRange:here];
            }
        });
        return 1;
    }
}

// U93 and U122 start at the probe's own NSView. Never post to a system or application
// queue, ask for focus or invoke menu actions. Let winit translate the keys.
int meridian_shortcut(int kind) {
    if (![NSThread isMainThread] || kind < 0 || kind > 2) return -1;
    @autoreleasepool {
        NSWindow *target = nil;
        for (NSWindow *window in NSApp.windows) {
            if (!window.isVisible || window.attachedSheet ||
                ![window.title isEqualToString:@"Meridian Optics · Workbench smoke"]) continue;
            if (target) return -2;
            target = window;
        }
        NSView *view = target.contentView;
        if (!view || view.window != target) return -3;
        NSEventModifierFlags flags = NSEventModifierFlagCommand;
        NSString *key = @"z";
        unsigned short code = 6;
        if (kind == 1) {
            flags |= NSEventModifierFlagShift;
            key = @"Z";
        } else if (kind == 2) {
            flags |= NSEventModifierFlagOption;
            key = @"p";
            code = 35;
        }
        NSTimeInterval now = NSProcessInfo.processInfo.systemUptime;
        NSEvent *(^event)(NSEventType, NSEventModifierFlags, unsigned short) =
            ^(NSEventType type, NSEventModifierFlags modifiers, unsigned short code) {
                return [NSEvent keyEventWithType:type location:NSZeroPoint
                        modifierFlags:modifiers timestamp:now windowNumber:target.windowNumber
                        context:nil characters:key charactersIgnoringModifiers:key
                        isARepeat:NO keyCode:code];
            };
        NSEvent *down = event(NSEventTypeKeyDown, flags, code);
        NSEvent *up = event(NSEventTypeKeyUp, flags, code);
        NSEvent *clear = event(NSEventTypeFlagsChanged, 0, 0);
        if (!down || !up || !clear) return -4;
        // Leave the current eframe callback before entering the input handler.
        dispatch_async(dispatch_get_main_queue(), ^{
            if (!target.isVisible || target.attachedSheet || view.window != target) return;
            [view keyDown:down];
            [view keyUp:up];
            [view flagsChanged:clear];
        });
        return 1;
    }
}

// Inspect only the disposable smoke window's own accessibility subtree.
// Return 0 while pending, 1 when the target is natively focused, and 2 when
// checked but the smoke window is not the key window.
int meridian_check_location(const char *path, int shown, int report) {
    if (![NSThread isMainThread] || !path || (shown != 0 && shown != 1)) return -1;
    @autoreleasepool {
        NSString *expected = [[NSString alloc] initWithUTF8String:path];
        if (!expected) return -2;
        for (NSWindow *window in NSApp.windows) {
            if (!window.isVisible || window.attachedSheet ||
                ![window.title isEqualToString:@"Meridian Optics · Workbench smoke"]) continue;
            NSView *view = window.contentView;
            NSMutableArray *todo = [NSMutableArray array];
            NSArray *roots = [view accessibilityChildren];
            if (roots) [todo addObjectsFromArray:roots];
            id<NSAccessibility> close = nil, gap = nil;
            NSUInteger remaining = 4096, closes = 0;
            BOOL pathElsewhere = NO;
            while (todo.count) {
                if (todo.count > remaining) return -3;
                --remaining;
                id<NSAccessibility> node = todo.lastObject;
                [todo removeLastObject];
                NSString *role = node.accessibilityRole;
                NSString *title = node.accessibilityTitle;
                NSString *help = node.accessibilityHelp;
                if ([role isEqualToString:NSAccessibilityButtonRole] &&
                    [title isEqualToString:@"Close"]) {
                    ++closes;
                    if (!close) close = node;
                }
                if ([role isEqualToString:NSAccessibilityCellRole] &&
                    [title isEqualToString:@"Surface 200 · rear · Gap mm"]) {
                    if (gap) return -4;
                    gap = node;
                }
                // Values can also be numbers or other native objects.
                if (!shown && ([expected isEqual:title] || [expected isEqual:help] ||
                               [expected isEqual:node.accessibilityValue]))
                    pathElsewhere = YES;
                NSArray *children = node.accessibilityChildren;
                if (children) [todo addObjectsFromArray:children];
            }
            if (report) fprintf(stderr, "Location shown=%d closes=%lu gap=%d key=%d\n",
                                shown, (unsigned long)closes, gap != nil, window.isKeyWindow);
            if (shown) {
                if (closes == 0) return 0;
                if (closes != 1 || !close ||
                    ![close.accessibilityHelp isEqualToString:expected]) return -5;
                if (!window.isKeyWindow) return 2;
                return [close isAccessibilityFocused] &&
                       [view accessibilityFocusedUIElement] == close;
            }
            if (closes || pathElsewhere || !gap) return 0;
            if (![@"48.93712567890123" isEqual:gap.accessibilityValue]) return -6;
            if (!window.isKeyWindow) return 2;
            return [gap isAccessibilityFocused] &&
                   [view accessibilityFocusedUIElement] == gap;
        }
        return 0;
    }
}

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
