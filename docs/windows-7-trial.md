# Warkah on Windows 7: the trial and its result

**Status:** closed. Windows 7 is not supported; Warkah needs Windows 10 or later.
**Last updated:** 2027-01-03

Many computers for hire still run Windows 7 (Ultimate, 64-bit, on the ones the owner tried in
Padang), and Warkah's releases do not start there. This trial was made to find out what it
would take. The owner's decision of 3 January 2027, on its result: not to go on.

A release's installer is refused by Windows 7 outright ("not a valid Win32 application", as
the owner saw on a hired computer), so nothing is left installed there.

## The result

The trial build was made (3 January 2027, run 53341677082, Warkah 3.0.1), and read before
anyone took it to a Windows 7 computer:

- **`warkah-cli.exe` would probably run.** It asks Windows only for libraries Windows 7 has
  (`kernel32`, `ntdll`, `advapi32`, `bcrypt`, `crypt32`, `ws2_32`). Not tried on Windows 7.
- **`warkah.exe` would not start.** It names four system libraries that came with Windows 8 or
  8.1: `combase.dll`, `api-ms-win-core-winrt-l1-1-0.dll`,
  `api-ms-win-core-winrt-error-l1-1-0.dll` and `windows.data.pdf.dll`. Windows 7 refuses a
  program that names a library it does not have.

They come from libraries Warkah uses, not from its own code:

- the `windows` crate (file dialogs, accessibility and more) takes its basic memory functions
  from `combase.dll`, and its WinRT and error calls from the two `api-ms-win-core-winrt` ones;
- printing (`vendor/winprint.rs`) draws pages with Windows' own PDF component,
  `windows.data.pdf.dll`, which is Windows 8.1's;
- `apps/warkah/src/animations.rs` asks WinRT whether animations are on.

## What a port would take

1. Load the four libraries late (a linker setting), so the program starts without them.
2. Patch a copy of the `windows` crate so the memory functions come from `ole32.dll`, which
   every Windows has, and carry that patch through each update of the crate.
3. Skip the WinRT calls on Windows 7.
4. Printing: leave it out there, or write another way to print. The largest part, and the one
   that matters most where people come to print.

And then what only a Windows 7 computer can say: the window library, drawing through an old
driver's OpenGL, accessibility. Only the owner could test any of it. That is a port to look
after for good, not a setting, which is why it stops here.

The workflow `windows7-trial.yml` stays, by hand only, as the way to make this build again
should the question come back. What follows is what the trial build is and how it was to be
tried.

## How it differs from a release

- It is built for Rust's Windows 7 target (`x86_64-win7-windows-msvc`) with the nightly
  compiler, which also builds the standard library. Rust gives that target no promise: it can
  stop building with any new compiler.
- It is a ZIP of the programs, not an installer. Nothing is written outside the folder it is
  unpacked to, apart from Warkah's own settings.
- It is made only on request (Actions ▸ Windows 7 trial ▸ Run workflow) and is not published.

## Trying it

1. Unpack the ZIP anywhere, such as the desktop.
2. Open `warkah.exe`.
3. If a window opens: type a line, insert a picture, save as `.docx`, open it again, and
   export a PDF.

## What to send back if it does not work

- **A message box before any window** (a missing `.dll`, or "is not a valid Win32
  application"): the exact words, or a photograph of it.
- **The window opens and closes, or stays white or black:** Warkah draws through Direct3D 12
  where there is one and through OpenGL otherwise, and Windows 7 has only the second. An old
  graphics driver may not have the OpenGL 3.3 it needs. Send the graphics card's name
  (Start ▸ right-click Computer ▸ Manage ▸ Device Manager ▸ Display adapters).
- **The command-line program alone:** open a command prompt in the folder and run
  `warkah-cli.exe --version`. Whether that prints a version says whether the programs start
  at all, apart from the graphics.
- Whether Computer ▸ Properties says Service Pack 1, and how much memory the computer has.

## What is known and not known

- Known: the build's command-line program runs on the build machine (a current Windows), and
  makes a `.docx` and a PDF there. The window program does not start on Windows 7 (above).
- Not known: whether the command-line program runs on Windows 7; nothing was run there.
- Not done: a 32-bit build, an installer, an update check for this build.
