// loads glorious core's main-process code and pulls functions out of it verbatim
import { readFileSync } from "fs";

export function load(indexJs: string) {
  const src = readFileSync(indexJs, "utf8");

  const grab = (start: string): string => {
    const at = src.indexOf(start);
    if (at < 0) throw new Error("not found: " + start);

    const end = src.indexOf("\n}", at);
    const semi = src[end + 2] === ";" ? 1 : 0;

    return src.slice(at, end + 2 + semi);
  };

  // every enum the copied code touches maps each key to its own name, like the real enums do
  const enumStub = new Proxy({}, { get: (_t, k) => k });

  const build = (pieces: string[], exports: string[], enums: string[]) => {
    const params = [...enums, "HEX_COLOR_MAX", "ALPHA_MAX", "Buffer"];
    const body = [grab("class RGBAColor {"), ...pieces.map((p) => (p.includes("\n") ? p : grab(p)))].join("\n");

    const factory = new Function(...params, `${body}\nreturn { ${exports.join(", ")} };`);
    return factory(...enums.map(() => enumStub), 255, 100, Buffer);
  };

  return { grab, build };
}

export const hex = (b: Uint8Array) => Array.from(b).map((x) => x.toString(16).padStart(2, "0")).join("");

export const rgb = (h: string) => ({
  r: parseInt(h.slice(0, 2), 16),
  g: parseInt(h.slice(2, 4), 16),
  b: parseInt(h.slice(4, 6), 16),
});

export function device(method: string, profileIndex: number, extra: object = {}, productId = "") {
  return {
    communicationMethod: method,
    deviceProfiles: [0, 1, 2].map((i) => ({ id: "p" + i, order: i })),
    rendererState: { productId, currentProfileData: { id: "p" + profileIndex, ...extra } },
  };
}
