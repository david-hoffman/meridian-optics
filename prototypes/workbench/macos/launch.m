// Local U33 test helper only. Open one exact application through LaunchServices.
// Never enumerate, activate, inspect or close unrelated applications.
#import <AppKit/AppKit.h>
#import <dispatch/dispatch.h>
#include <stdio.h>

static BOOL waitFor(NSTimeInterval seconds, BOOL (^ready)(void)) {
    NSTimeInterval until = NSProcessInfo.processInfo.systemUptime + seconds;
    while (!ready()) {
        if (NSProcessInfo.processInfo.systemUptime >= until) return NO;
        @autoreleasepool {
            [NSRunLoop.mainRunLoop runUntilDate:[NSDate dateWithTimeIntervalSinceNow:0.1]];
        }
    }
    return YES;
}

static BOOL samePath(NSURL *actual, NSURL *expected) {
    return [actual.URLByResolvingSymlinksInPath.path
            isEqualToString:expected.URLByResolvingSymlinksInPath.path];
}

int main(int argc, const char *argv[]) {
    @autoreleasepool {
        if (argc != 3) return 2;
        NSURL *url = [NSURL fileURLWithPath:@(argv[1]) isDirectory:YES];
        NSBundle *bundle = [NSBundle bundleWithURL:url];
        NSString *home = @(argv[2]);
        NSString *store = [home stringByAppendingPathComponent:
                           @"Library/Application Support/meridian-optics/recovery-v1"];
        if (![bundle.bundleIdentifier isEqualToString:@"local.meridian-optics.workbench"] ||
            ![bundle.executableURL.lastPathComponent isEqualToString:@"meridian-workbench"] ||
            [NSFileManager.defaultManager fileExistsAtPath:store]) {
            fprintf(stderr, "Expected a local workbench bundle and unused test home\n");
            return 1;
        }

        NSWorkspaceOpenConfiguration *config = [NSWorkspaceOpenConfiguration configuration];
        config.createsNewApplicationInstance = YES;
        config.allowsRunningApplicationSubstitution = NO;
        config.promptsUserIfNeeded = NO;
        config.addsToRecentItems = NO;
        // R03. The launcher has its own build tools. Give the installed
        // process a fresh home and no command search path to those tools.
        config.environment = @{@"HOME": home,
                               @"PATH": [home stringByAppendingPathComponent:@"Empty bin"]};
        __block NSRunningApplication *app;
        __block NSError *failure;
        __block BOOL completed = NO;
        [NSWorkspace.sharedWorkspace openApplicationAtURL:url configuration:config
                                        completionHandler:^(NSRunningApplication *launched, NSError *error) {
            dispatch_async(dispatch_get_main_queue(), ^{
                app = launched;
                failure = error;
                completed = YES;
            });
        }];
        if (!waitFor(15, ^{ return completed; })) {
            fprintf(stderr, "LaunchServices timed out before identifying the test instance. "
                            "No termination request sent.\n");
            return 1;
        }
        if (!app || failure) {
            fprintf(stderr, "LaunchServices failed: %s\n",
                    failure ? failure.localizedDescription.UTF8String : "no application");
            return 1;
        }
        if (![app.bundleIdentifier isEqualToString:bundle.bundleIdentifier] ||
            !samePath(app.bundleURL, url) || !samePath(app.executableURL, bundle.executableURL)) {
            fprintf(stderr, "LaunchServices returned an unexpected application or an early exit\n");
            return 1;
        }
        BOOL started = waitFor(15, ^BOOL{
            return app.isTerminated || (app.isFinishedLaunching &&
                   [NSFileManager.defaultManager fileExistsAtPath:store]);
        }) && !waitFor(1, ^BOOL{ return app.isTerminated; });
        if (app.isTerminated) {
            fprintf(stderr, "The private workbench instance exited before the quit check\n");
            return 1;
        }
        // Both termination calls can return before the process exits. Keep
        // pumping the run loop to observe this exact instance. Forced cleanup
        // always fails the pilot even when the exit is confirmed.
        if (![app terminate] || !waitFor(5, ^BOOL{ return app.isTerminated; })) {
            BOOL sent = !app.isTerminated && [app forceTerminate];
            BOOL stopped = waitFor(4, ^BOOL{ return app.isTerminated; });
            fprintf(stderr, "The private workbench did not quit normally. "
                            "Force request %s, exit %s.\n",
                    sent ? "sent" : "not sent", stopped ? "confirmed" : "unconfirmed");
            return 1;
        }
        if (!started) {
            fprintf(stderr, "The local workbench did not initialize its private recovery store\n");
            return 1;
        }
        return 0;
    }
}
