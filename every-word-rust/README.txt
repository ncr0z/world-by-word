Every word is a world, native version in Rust

START (Windows)
  1. Unzip the folder.
  2. Double-click run.bat. If Rust is missing, it opens the download page and tells you what to do.
  3. After the first build, just open "Every word is a world.exe".

START (Linux, no sound)
  cargo run --release

CONTROLS
  Type            make a world (the first letter after a finished word starts a new one)
  Enter           fly down, or back to orbit
  Tab             surprise me
  Drag, scroll    turn or steer, change height
  Arrow keys      steer; up and down change speed near the ground
  F1  hide the controls     F2  detail     F3  sound     F11  full screen     Esc  quit

The bottom right corner names the graphics card in use, the frame rate and the card's time per frame.
If it names the wrong card: Windows Settings > System > Display > Graphics, add the .exe, choose High performance.

The Inter font (rsms.me/inter) is built in, under the SIL Open Font License 1.1.
