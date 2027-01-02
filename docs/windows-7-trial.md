# Warkah on Windows 7: a trial build

**Status:** a trial, not a release. Nobody has run this build on Windows 7 yet.
**Last updated:** 2027-01-02

Warkah's releases need Windows 10 or later. Many computers for hire still run Windows 7, so
this build is made to find out whether Warkah can run there. It is for 64-bit Windows 7 with
Service Pack 1.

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
  makes a `.docx` and a PDF there.
- Not known: everything on Windows 7 itself: whether the window opens, the file dialogs, the
  clipboard, printing, fonts, the screen reader support, the AI Agent and Notulen Offline.
- Not done: a 32-bit build, an installer, an update check for this build.
