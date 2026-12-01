// Usage: node screen-capture.mjs list | shot <windowId>
// Deliberately exposes only listing and capture from axuse's Linux driver.
import { LinuxDriver } from "../third_party/axuse/src/desktop/linux.js";
import { X11Client } from "../third_party/axuse/src/desktop/x11.js";

// Work around an axuse bug (c7f2fa4): the X reply length of a 32-bit property is
// a count of 4-byte items, but is used as a byte count, which truncates the
// window list. Read the full length from the same reply buffer.
X11Client.prototype.getPropertyU32s = async function (window, name) {
  const { format, value, valueLen } = await this.getProperty(window, name);
  if (format !== 32) return [];
  const available = value.buffer.byteLength - value.byteOffset;
  const full = Buffer.from(value.buffer, value.byteOffset, Math.min(valueLen * 4, available));
  const out = [];
  for (let o = 0; o + 4 <= full.length; o += 4) out.push(full.readUInt32LE(o));
  return out;
};

const [command, id] = process.argv.slice(2);
const driver = new LinuxDriver(process.env.DISPLAY);
try {
  const { windows } = await driver.windows();
  if (command === "list") {
    const rows = windows
      .filter((w) => w.title)
      .map((w) => ({ id: w.window_id, title: w.title, application: w.application ?? "" }));
    console.log(JSON.stringify(rows));
  } else if (command === "shot") {
    const target = windows.find((w) => String(w.window_id) === id);
    if (!target?.bounds) throw new Error("no visible window with that id");
    let { x, y, w, h } = target.bounds;
    // Trim the part left of or above the screen, so nothing outside the window is added.
    if (x < 0) { w += x; x = 0; }
    if (y < 0) { h += y; y = 0; }
    const shot = await driver.screenshot({ x, y, w, h, budgetBytes: 1_500_000 });
    console.log(shot.base64);
  } else {
    throw new Error("expected: list | shot <windowId>");
  }
} catch (error) {
  console.error(error.message);
  process.exitCode = 1;
} finally {
  driver.dispose();
}
