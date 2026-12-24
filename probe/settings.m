// A probe, not for merge. Keeps and reads settings the way Hako does, as the app
// whose bundle it is in, and moves files to the Trash the way Homebrew does.
#import <Foundation/Foundation.h>

int main(int argc, char **argv) {
  @autoreleasepool {
    NSString *what = @(argv[1]);
    if ([what isEqual:@"trash"]) {
      NSError *error = nil;
      BOOL done = [NSFileManager.defaultManager trashItemAtURL:[NSURL fileURLWithPath:@(argv[2])]
                                              resultingItemURL:nil
                                                         error:&error];
      printf("%s", done ? "trashed" : error.localizedDescription.UTF8String);
      return done ? 0 : 1;
    }
    NSUserDefaults *settings = NSUserDefaults.standardUserDefaults;
    NSString *kept = [settings stringForKey:@"launcherHotkey"];
    if ([what isEqual:@"read"]) {
      printf("%s", kept ? kept.UTF8String : "-");
      return 0;
    }
    // write <text> <seconds to go on for>
    sleep(1);
    [settings setObject:@(argv[2]) forKey:@"launcherHotkey"];
    [NSThread sleepForTimeInterval:atof(argv[3])];
    _exit(0);
  }
}
