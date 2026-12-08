#import <AppKit/AppKit.h>
#import <Foundation/Foundation.h>
#include <mach-o/dyld.h>
#include <stdlib.h>
#include <string.h>
extern void ko_schedule(void);
extern int ko_update_status(void);
extern int ko_updates_configured(void);
extern void ko_shutdown(void);
extern int ko_resident_ready(void);

static NSString *label(void) { return @"kr.ko-eng.resident"; }
static NSString *agentPath(void) {
    return [[NSHomeDirectory() stringByAppendingPathComponent:@"Library/LaunchAgents"] stringByAppendingPathComponent:[label() stringByAppendingString:@".plist"]];
}
static NSString *executablePath(void) {
    uint32_t size=0;
    _NSGetExecutablePath(NULL,&size);
    char *buffer=malloc(size);
    if (!buffer) return nil;
    if (_NSGetExecutablePath(buffer,&size)!=0) { free(buffer); return nil; }
    NSString *path=[[[NSFileManager defaultManager] stringWithFileSystemRepresentation:buffer length:strlen(buffer)] stringByResolvingSymlinksInPath];
    free(buffer);
    return path;
}
int ko_native_autostart(int action) {
    @autoreleasepool {
        NSString *path=agentPath();
        NSFileManager *fm=[NSFileManager defaultManager];
        if (action==0) {
            if (![fm fileExistsAtPath:path]) return 0;
            return [fm removeItemAtPath:path error:NULL] ? 0 : -1;
        }
        NSString *exe=executablePath();
        if (!exe || ![exe isAbsolutePath]) return -1;
        NSArray *arguments=@[exe,@"--resident"];
        if (action==1) {
            if (![fm createDirectoryAtPath:[path stringByDeletingLastPathComponent] withIntermediateDirectories:YES attributes:nil error:NULL]) return -1;
            NSDictionary *config=@{@"Label":label(),@"ProgramArguments":arguments,@"RunAtLoad":@YES,@"KeepAlive":@NO,@"LimitLoadToSessionType":@"Aqua"};
            return [config writeToFile:path atomically:YES] ? 1 : -1;
        }
        if (![fm fileExistsAtPath:path]) return 0;
        NSDictionary *config=[NSDictionary dictionaryWithContentsOfFile:path];
        if (!config) return -1;
        return [config[@"ProgramArguments"] isEqual:arguments] && [config[@"RunAtLoad"] isEqual:@YES] ? 1 : 0;
    }
}
static NSString *updateLabel(void) {
    switch(ko_update_status()) {
        case 0: return @"Updates: current";
        case 1: return @"Updates: new version available";
        case 2: return @"Updates: check failed";
        case 3: return @"Updates: checking...";
        case 4: return @"Updates: release key not configured";
        default: return @"Updates: not checked";
    }
}
@interface KoMenu : NSObject <NSMenuDelegate, NSApplicationDelegate>
@property(nonatomic,strong) NSStatusItem *statusItem;
@property(nonatomic,strong) NSMenuItem *startupItem;
@property(nonatomic,strong) NSMenuItem *updateItem;
@property(nonatomic,strong) NSMenuItem *checkItem;
@property(nonatomic,strong) NSTimer *timer;
- (void)check:(id)sender;
- (void)ready:(id)sender;
- (void)toggle:(id)sender;
- (void)quit:(id)sender;
@end
@implementation KoMenu
- (void)check:(id)sender { (void)sender; ko_schedule(); }
- (void)ready:(id)sender { (void)sender; if (!ko_resident_ready()) [NSApp terminate:nil]; else ko_schedule(); }
- (void)toggle:(id)sender {
    (void)sender;
    int state=ko_native_autostart(-1);
    if(state<0 || ko_native_autostart(state?0:1)<0) {
        NSAlert *alert=[NSAlert new]; alert.messageText=@"Could not change login startup registration.";
        [alert runModal];
    }
}
- (void)quit:(id)sender { (void)sender; [NSApp terminate:nil]; }
- (void)applicationWillTerminate:(NSNotification *)note { (void)note; [self.timer invalidate]; ko_shutdown(); }
- (void)menuWillOpen:(NSMenu *)menu {
    (void)menu;
    self.updateItem.title=updateLabel();
    self.checkItem.enabled=ko_updates_configured() && ko_update_status()!=3;
    int state=ko_native_autostart(-1);
    self.startupItem.state=state==1?NSControlStateValueOn:NSControlStateValueOff;
    self.startupItem.enabled=state>=0;
}
@end
int ko_native_run(void) {
    @autoreleasepool {
        [NSApplication sharedApplication];
        [NSApp setActivationPolicy:NSApplicationActivationPolicyAccessory];
        KoMenu *controller=[KoMenu new];
        NSApp.delegate=controller;
        controller.statusItem=[[NSStatusBar systemStatusBar] statusItemWithLength:NSVariableStatusItemLength];
        if (!controller.statusItem || !controller.statusItem.button) return 2;
        controller.statusItem.button.title=@"한/A";
        NSMenu *menu=[NSMenu new];
        menu.autoenablesItems=NO;
        menu.delegate=controller;
        controller.updateItem=[[NSMenuItem alloc] initWithTitle:updateLabel() action:nil keyEquivalent:@""];
        controller.updateItem.enabled=NO;
        [menu addItem:controller.updateItem];
        NSMenuItem *check=[[NSMenuItem alloc] initWithTitle:@"Check for updates" action:@selector(check:) keyEquivalent:@""];
        check.target=controller; controller.checkItem=check;
        check.enabled=ko_updates_configured(); [menu addItem:check];
        controller.startupItem=[[NSMenuItem alloc] initWithTitle:@"Start at login" action:@selector(toggle:) keyEquivalent:@""];
        controller.startupItem.target=controller; [menu addItem:controller.startupItem];
        [menu addItem:[NSMenuItem separatorItem]];
        NSMenuItem *quit=[[NSMenuItem alloc] initWithTitle:@"Quit ko-eng" action:@selector(quit:) keyEquivalent:@"q"];
        quit.target=controller; [menu addItem:quit];
        controller.statusItem.menu=menu;
        if (ko_updates_configured()) {
            controller.timer=[NSTimer scheduledTimerWithTimeInterval:21600 target:controller selector:@selector(check:) userInfo:nil repeats:YES];
            controller.timer.tolerance=300;
            ko_schedule();
        }
        [controller performSelector:@selector(ready:) withObject:nil afterDelay:0];
        [NSApp run];
        [controller.timer invalidate];
        return 0;
    }
}
