#import <AppKit/AppKit.h>
#import <ApplicationServices/ApplicationServices.h>

typedef void (*Signal)(int);
static NSMutableArray *registrations;

static void observe(NSNotificationCenter *center, NSString *name, Signal signal, int code) {
    id token = [center addObserverForName:name object:nil queue:nil
        usingBlock:^(NSNotification *note) { signal(code); }];
    [registrations addObject:@[center, token]];
}

int wm_watch(void *unused, Signal signal) {
    for (NSArray *pair in registrations) [pair[0] removeObserver:pair[1]];
    registrations = nil;
    if (signal) {
        registrations = [NSMutableArray new];
        NSNotificationCenter *center = NSNotificationCenter.defaultCenter;
        observe(center, NSApplicationDidChangeScreenParametersNotification, signal, 1);
        observe(NSWorkspace.sharedWorkspace.notificationCenter, NSWorkspaceDidWakeNotification, signal, 2);
        observe(center, NSSystemClockDidChangeNotification, signal, 3);
        observe(center, NSSystemTimeZoneDidChangeNotification, signal, 3);
    }
    return 1;
}

int wm_available(void) {
    @autoreleasepool {
        NSDictionary *s = CFBridgingRelease(CGSessionCopyCurrentDictionary());
        return [s[(__bridge NSString *)kCGSessionOnConsoleKey] boolValue] &&
               [s[(__bridge NSString *)kCGSessionLoginDoneKey] boolValue] &&
               ![s[@"CGSSessionScreenIsLocked"] boolValue] && !CGDisplayIsAsleep(CGMainDisplayID());
    }
}

// Per-user RunAtLoad only. Never bootstrap or execute a job from the editor.
int wm_login(int mode) {
    @autoreleasepool {
        NSString *label = @"com.solodevabu.workspacemanager.login";
        NSString *directory = [NSHomeDirectory() stringByAppendingPathComponent:@"Library/LaunchAgents"];
        NSString *path = [directory stringByAppendingPathComponent:[label stringByAppendingString:@".plist"]];
        NSFileManager *manager = NSFileManager.defaultManager;
        NSArray *args = @[NSBundle.mainBundle.executablePath, @"--login"];
        if (mode < 0) return [[NSDictionary dictionaryWithContentsOfFile:path][@"ProgramArguments"] isEqual:args];
        if (mode == 0) return ![manager fileExistsAtPath:path] || [manager removeItemAtPath:path error:nil] ? 0 : -1;
        if (![manager createDirectoryAtPath:directory withIntermediateDirectories:YES attributes:nil error:nil]) return -1;
        NSDictionary *job = @{@"Label":label, @"ProgramArguments":args, @"RunAtLoad":@YES,
                              @"LimitLoadToSessionType":@"Aqua"};
        return [job writeToFile:path atomically:YES] ? 1 : -1;
    }
}
