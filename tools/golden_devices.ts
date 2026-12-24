// usage: bun tools/golden_devices.ts index.js > tests/golden/devices.json

import { grab } from "./core";

const TRANSPORTS = { USB: "usb", Reciever: "dongle" };

const hex4 = (number: string) => parseInt(number).toString(16).padStart(4, "0");

const golden: Record<string, string[]> = {};

const handlers = grab("const DeviceProductIdHandlerMap = {").matchAll(
  /^ {2}\[DeviceProductIdentifier\.(\w+)\]: ((?:Mouse|Model)\w+)/gm,
);

for (const [, product, handler] of handlers) {
  const definition = grab(`  productId: DeviceProductIdentifier.${product},`).replace(/^\s*\/\/.*$/gm, "");
  const limit = definition.match(/dpiSections: DPISections_(\d+)/)?.[1];
  golden[product] = [handler, `dpi ${limit}`];

  for (const [method, transport] of Object.entries(TRANSPORTS)) {
    const connection = definition.match(new RegExp(`^ {4}${method}: \\{[^]*?^ {4}\\}`, "m"))?.[0] ?? "";
    const numbers = [...connection.matchAll(/"(0x[0-9a-f]+)"/gi)].map(([, number]) => hex4(number));
    if (numbers.length === 0) continue;
    if (numbers.length < 6) throw new Error(`${product} ${method}: expected at least 6 numbers, got ${numbers}`);

    const [vid, pid, writePage, write, readPage, read] = numbers;
    golden[product].push(`${transport} ${vid}:${pid} write ${writePage}:${write} read ${readPage}:${read}`);
  }
}

console.log(JSON.stringify(golden, null, 1));
