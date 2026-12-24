import { readFileSync } from "fs";

export const METHODS = { usb: "USB", dongle: "Reciever" };

export const build = (functions: string[], constants: string[], enums: string[]) => {
  const body = [
    grab("class RGBAColor {"),
    ...constants.map((constant) => (constant.endsWith(";") ? constant : grab(constant))),
    ...functions.map((name) => grab(`function ${name}(`)),
    `return { ${functions.join(", ")} };`,
  ];

  // RGBAColor reads HEX_COLOR_MAX and ALPHA_MAX from its module
  const factory = new Function(...enums, "HEX_COLOR_MAX", "ALPHA_MAX", "Buffer", body.join("\n"));
  return factory(...enums.map(() => enumStub), 255, 100, Buffer);
};

export const hex = (bytes: Uint8Array) => Array.from(bytes, (byte) => byte.toString(16).padStart(2, "0")).join("");

export const rgb = (color: string) => ({
  r: parseInt(color.slice(0, 2), 16),
  g: parseInt(color.slice(2, 4), 16),
  b: parseInt(color.slice(4, 6), 16),
});

export const device = (method: string, profileIndex: number, extra: object = {}, productId = "") => ({
  communicationMethod: method,
  deviceProfiles: [0, 1, 2].map((order) => ({ id: `p${order}`, order })),
  rendererState: { productId, currentProfileData: { id: `p${profileIndex}`, ...extra } },
});

// prints the packets one protocol's products build
// they have to build the same ones so a single fixture covers them all
export const print = (products: string[], packets: (product: string) => Record<string, string[]>) => {
  const [first, ...others] = products.map((product) => JSON.stringify(packets(product), null, 1));

  const odd = others.findIndex((other) => other !== first);
  if (odd >= 0) throw new Error(`${products[odd + 1]} does not build the same packets as ${products[0]}`);

  console.log(first);
};

const path = process.argv[2];
if (!path) throw new Error("pass the path to core's out/main/index.js");
const source = readFileSync(path, "utf8");

const enumStub = new Proxy({}, { get: (_target, key) => key });

export const grab = (start: string) => {
  const at = source.indexOf(start);
  if (at < 0) throw new Error(`not found in core's code: ${start}`);

  const end = source.indexOf("\n}", at) + 2;
  return source.slice(at, source[end] === ";" ? end + 1 : end);
};
