//! What each system called things.
//!
//! In a template, `@1` and `@2` are the first and second name typed, `@+` all
//! from the second, `@*` all of them, `@e` one line for each, `@s` and `@d` one
//! line per source and the destination, `@p` a quoted search pattern, `@n` a
//! file name pattern, `@v` an OpenVMS protection, and `@0` everything as typed.

pub const SYSTEMS: [&str; 7] =
    ["AIX", "Solaris", "HP-UX", "MS-DOS", "Windows XP", "OpenVMS", "CP/M"];

/// A template for each system, `-` meaning there was nothing like it.
pub type Entry = [&'static str; 7];

/// An entry where the three Unixes agree.
const fn unix(
    u: &'static str,
    dos: &'static str,
    windows: &'static str,
    vms: &'static str,
    cpm: &'static str,
) -> Entry {
    [u, u, u, dos, windows, vms, cpm]
}

const UNAME_VMS: &str = "WRITE SYS$OUTPUT F$GETSYI(\"VERSION\")";

#[rustfmt::skip]
pub fn entry(command: &str) -> Option<Entry> {
    Some(match command {
        "ls" => unix("ls @*", "DIR @*", "DIR @*", "DIRECTORY @*", "DIR @*"),
        "ls -a" => unix("ls -a @*", "DIR /A @*", "DIR /A @*", "DIRECTORY @*", "STAT *.*"),
        "ls -l" => ["ls -l @*", "ls -l @*", "ll @*", "DIR @*", "DIR @*", "DIRECTORY/SIZE/DATE/PROTECTION @*", "STAT *.*"],
        "ls -al" => ["ls -al @*", "ls -al @*", "ll -a @*", "DIR /A @*", "DIR /A @*", "DIRECTORY/SIZE/DATE/PROTECTION @*", "STAT *.*"],
        "ls -R" => unix("ls -R @*", "DIR /S @*", "DIR /S @*", "DIRECTORY [...]", "-"),
        "cd" => unix("cd @*", "CD @*", "CD @*", "SET DEFAULT @1", "-"),
        "pwd" => unix("pwd", "CD", "CD", "SHOW DEFAULT", "-"),
        "cp" => unix("cp @*", "COPY @s @d", "COPY @s @d", "COPY @s @d", "PIP @d=@s"),
        "cp -r" => unix("cp -r @*", "XCOPY @s @d /S /E", "XCOPY @s @d /E /I", "BACKUP [.@s...] [.@d...]", "-"),
        "mv" => unix("mv @*", "MOVE @s @d", "MOVE @s @d", "RENAME @s @d", "REN @d=@s"),
        "rm" => unix("rm @*", "DEL @e", "DEL @e", "DELETE @e;*", "ERA @e"),
        "rm -r" => unix("rm -r @*", "DELTREE @e", "RMDIR /S @e", "DELETE [.@e...]*.*;*", "-"),
        "mkdir" => unix("mkdir @*", "MD @e", "MKDIR @e", "CREATE/DIRECTORY [.@e]", "-"),
        "rmdir" => unix("rmdir @*", "RD @e", "RMDIR @e", "DELETE @e.DIR;1", "-"),
        "touch" => unix("touch @*", "COPY /B @e+,,", "COPY /B @e+,,", "APPEND/NEW_VERSION NL: @e", "SAVE 0 @e"),
        "cat" => unix("cat @*", "TYPE @e", "TYPE @e", "TYPE @e", "TYPE @e"),
        "more" => unix("more @*", "MORE < @e", "MORE @e", "TYPE/PAGE @e", "TYPE @e  (Ctrl-S pauses)"),
        "head" => unix("head @*", "-", "-", "-", "-"),
        "tail" => unix("tail @*", "-", "-", "TYPE/TAIL @e", "-"),
        "tail -f" => unix("tail -f @*", "-", "-", "TYPE/TAIL/CONTINUOUS @e", "-"),
        "grep" => unix("grep @*", "FIND @p @+", "FINDSTR /C:@p @+", "SEARCH @+ @p", "-"),
        "grep -i" => unix("grep -i @*", "FIND /I @p @+", "FINDSTR /I /C:@p @+", "SEARCH @+ @p", "-"),
        "grep -r" => unix("find @2 -type f | xargs grep @1", "-", "FINDSTR /S /C:@p @2\\*", "SEARCH [...]*.* @p", "-"),
        "grep -ir" => unix("find @2 -type f | xargs grep -i @1", "-", "FINDSTR /S /I /C:@p @2\\*", "SEARCH [...]*.* @p", "-"),
        "find" => unix("find @0", "DIR @n /S /B", "DIR @n /S /B", "DIRECTORY [...]@n", "-"),
        "wc" => unix("wc @*", "FIND /V /C \"\" @e  (lines only)", "FIND /V /C \"\" @e  (lines only)", "-", "-"),
        "sort" => unix("sort @*", "SORT < @1", "SORT @1", "SORT @1 SYS$OUTPUT", "-"),
        "diff" => unix("diff @*", "FC @1 @2", "FC @1 @2", "DIFFERENCES @1 @2", "-"),
        "echo" => unix("echo @*", "ECHO @*", "ECHO @*", "WRITE SYS$OUTPUT \"@*\"", "-"),
        "clear" => unix("clear", "CLS", "CLS", "-", "-"),
        "man" => unix("man @*", "HELP @*", "HELP @*", "HELP @*", "-"),
        "history" => unix("fc -l", "DOSKEY /HISTORY", "DOSKEY /HISTORY", "RECALL/ALL", "-"),
        "env" => unix("env", "SET", "SET", "SHOW SYMBOL *", "-"),
        "date" => unix("date", "DATE  (and TIME)", "DATE /T  (and TIME /T)", "SHOW TIME", "-"),
        "chmod" => unix("chmod @*", "ATTRIB +R @+  (read-only is all)", "ATTRIB +R @+  (read-only flag)", "SET PROTECTION=(O:RWED,G:RE,W) @+  (adjust to suit)", "STAT @+ $R/O  (read-only is all)"),
        "chmod +w" => unix("chmod @*", "ATTRIB -R @+", "ATTRIB -R @+", "SET PROTECTION=(O:RWED) @+", "STAT @+ $R/W"),
        "chmod =w" => unix("chmod @*", "ATTRIB -R @+", "ATTRIB -R @+", "SET PROTECTION=@v @+", "STAT @+ $R/W"),
        "chmod =r" => unix("chmod @*", "ATTRIB +R @+", "ATTRIB +R @+", "SET PROTECTION=@v @+", "STAT @+ $R/O"),
        "chmod +x" => unix("chmod @*", "Name it .BAT, .COM or .EXE", "Name it .BAT, .CMD or .EXE", "SET PROTECTION=(O:RWED) @+", "Name it .COM"),
        "ps" => unix("ps", "MEM /C", "TASKLIST", "SHOW PROCESS", "-"),
        "ps all" => unix("ps -ef", "MEM /C", "TASKLIST /V", "SHOW SYSTEM", "-"),
        "top" => ["topas", "prstat", "top", "-", "TASKMGR", "MONITOR PROCESSES/TOPCPU", "-"],
        "kill" => unix("kill @*", "-", "TASKKILL /PID @e", "STOP/IDENTIFICATION=@e", "-"),
        "kill -9" => unix("kill -9 @*", "-", "TASKKILL /F /PID @e", "STOP/IDENTIFICATION=@e", "-"),
        "df" => ["df -k", "df -k", "bdf", "CHKDSK", "CHKDSK", "SHOW DEVICE D", "STAT"],
        "df -h" => ["df -g", "df -k", "bdf", "CHKDSK", "CHKDSK", "SHOW DEVICE D", "STAT"],
        "du" => unix("du -k @*", "DIR /S @*", "DIR /S @*", "DIRECTORY/SIZE/TOTAL [...]", "STAT *.*"),
        "du -s" => unix("du -sk @*", "DIR /S @*", "DIR /S @*", "DIRECTORY/SIZE/GRAND_TOTAL [...]", "STAT *.*"),
        "free" => ["svmon -G", "vmstat", "swapinfo -tm", "MEM", "SYSTEMINFO", "SHOW MEMORY", "-"],
        "uname" => ["uname", "uname", "uname", "VER", "VER", UNAME_VMS, "-"],
        "uname -a" => ["oslevel", "uname -a", "uname -a", "VER", "VER", UNAME_VMS, "-"],
        "whoami" => ["whoami", "who am i", "whoami", "-", "ECHO %USERNAME%", "WRITE SYS$OUTPUT F$GETJPI(\"\",\"USERNAME\")", "-"],
        "who" => unix("who", "-", "QUERY USER", "SHOW USERS", "-"),
        "ifconfig" => ["ifconfig -a", "ifconfig -a", "lanscan, then ifconfig lan0", "-", "IPCONFIG", "TCPIP SHOW INTERFACE", "-"],
        "ping" => ["ping @*", "ping -s @*", "ping @*", "-", "PING @*", "TCPIP PING @*", "-"],
        "netstat" => unix("netstat -an", "-", "NETSTAT -AN", "TCPIP SHOW DEVICE", "-"),
        "traceroute" => unix("traceroute @*", "-", "TRACERT @*", "TCPIP TRACEROUTE @*", "-"),
        "shutdown" => ["shutdown -F", "shutdown -y -i5 -g0", "shutdown -h -y 0", "Flip the power switch", "SHUTDOWN -S -T 0", "@SYS$SYSTEM:SHUTDOWN", "Flip the power switch"],
        "reboot" => ["shutdown -Fr", "shutdown -y -i6 -g0", "shutdown -r -y 0", "Press Ctrl+Alt+Del", "SHUTDOWN -R -T 0", "@SYS$SYSTEM:SHUTDOWN", "Press the reset button"],
        "tar x" => unix("tar xf @1 @+", "-", "-", "-", "-"),
        "tar xz" => unix("gzip -dc @1 | tar xf - @+", "-", "-", "-", "-"),
        "tar c" => unix("tar cf @1 @+", "-", "-", "-", "-"),
        "tar cz" => unix("tar cf - @+ | gzip > @1", "-", "-", "-", "-"),
        _ => return None,
    })
}

/// The option letters that change the answer.
pub fn vary(command: &str) -> &'static str {
    match command {
        "ls" => "alR",
        "cp" | "rm" => "r",
        "grep" => "ir",
        "tail" => "f",
        "kill" => "9",
        "df" => "h",
        "du" => "s",
        "uname" => "a",
        _ => "",
    }
}

/// The option letters the answer already covers.
pub fn covered(command: &str) -> &'static str {
    match command {
        "du" => "hk",
        "df" => "k",
        "netstat" => "an",
        "ifconfig" => "a",
        "cp" | "rm" => "R",
        _ => "",
    }
}

/// Names shown when none were typed.
pub fn stand_ins(command: &str) -> &'static str {
    match command {
        "cd" | "mkdir" | "rmdir" => "DIR",
        "cp" => "FILE NEWFILE",
        "mv" => "OLD NEW",
        "rm" | "cat" | "more" | "head" | "tail" | "touch" | "wc" | "sort" => "FILE",
        "grep" => "TEXT FILE",
        "diff" => "FILE1 FILE2",
        "chmod" => "MODE FILE",
        "kill" => "PID",
        "ping" | "traceroute" => "HOST",
        "tar" => "archive.tar FILES",
        _ => "",
    }
}
