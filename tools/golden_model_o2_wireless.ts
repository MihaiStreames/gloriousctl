// model o2 wireless: runs glorious core's packet builders on fixed inputs
// usage: bun tools/golden_model_o2_wireless.ts <out/main/index.js> > tests/golden/model_o2_wireless.json
import { device, hex, load, rgb } from "./core";

const { build } = load(process.argv[2]);
const G = build(
  [
    "const LEDEffectBufferData = {",
    "function PreparePresetEffectBuffers(",
    "function PrepareProfileUpdateBuffer2(",
    "function PreparePerformanceBuffers2(",
    "const STANDBY_DISABLED_BYTE = 255;\nconst STANDBY_MAX_MINUTES = 15;",
    "function PrepareStandbyBuffer(",
  ],
  ["PreparePresetEffectBuffers", "PrepareProfileUpdateBuffer2", "PreparePerformanceBuffers2", "PrepareStandbyBuffer"],
  ["PresetLightingEffectIdentifier"],
);

const METHODS: Record<string, string> = { usb: "USB", dongle: "Reciever" };
const out: Record<string, string[]> = {};

const lightingCases = [
  { name: "breathing3", profile: 0, effect: "Breathing", colors: ["ff0000", "00ff00", "0000ff"], speed: 63, brightness: 3, wireless: 100 },
  { name: "glorious", profile: 1, effect: "GloriousMode", colors: ["ff0000"], speed: 50, brightness: 60, wireless: null },
  { name: "solid6", profile: 2, effect: "NormallyOn", colors: ["010203", "040506", "070809", "0a0b0c", "0d0e0f", "101112"], speed: 0, brightness: 0, wireless: 47 },
  { name: "off", profile: 0, effect: "LEDOFF", colors: [], speed: 100, brightness: 100, wireless: null },
];

for (const c of lightingCases) {
  for (const m of ["usb", "dongle"]) {
    const dev = device(METHODS[m], c.profile, {
      presetLightingState: {
        effectIdentifier: c.effect,
        colors: c.colors.map(rgb),
        speed: c.speed,
        brightness: c.brightness,
        wirelessBrightness: c.wireless ?? c.brightness,
        separateWiredAndWirelessBrightness: c.wireless != null,
      },
    });

    const bufs = [Buffer.alloc(64), Buffer.alloc(64), Buffer.alloc(64)];
    G.PreparePresetEffectBuffers(bufs[0], bufs[1], bufs[2], dev);
    out[`lighting_${c.name}_${m}`] = (m === "usb" ? bufs.slice(0, 1) : bufs).map(hex);
  }
}

const perfCases = [
  {
    name: "default", profile: 0,
    state: { dpiSelectIndex: 2, LodValue: 1, DebounceValue: 2, pollingrate: 1000, MotionSyncFlag: false,
      DpiStage: [["400", "#FFA40D"], ["800", "#26B4FF"], ["1600", "#FF2626"], ["3200", "#18B30A"]] },
  },
  {
    name: "six", profile: 1,
    state: { dpiSelectIndex: 4, LodValue: 2, DebounceValue: 16, pollingrate: 500, MotionSyncFlag: true,
      DpiStage: [["100", "#010203"], ["850", "#040506"], ["12800", "#070809"], ["19950", "#0A0B0C"], ["26000", "#0D0E0F"], ["5000", "#101112"]] },
  },
  {
    name: "one", profile: 2,
    state: { dpiSelectIndex: 0, LodValue: 1, DebounceValue: 0, pollingrate: 125, MotionSyncFlag: false,
      DpiStage: [["1600", "#FFFFFF"]] },
  },
];

for (const c of perfCases) {
  for (const m of ["usb", "dongle"]) {
    const state = { ...c.state, DpiStage: c.state.DpiStage.map(([v, color]) => ({ value: Number(v), color })) };
    out[`perf_${c.name}_${m}`] = G.PreparePerformanceBuffers2(device(METHODS[m], c.profile), state).map(hex);
  }
}

for (const m of ["usb", "dongle"]) {
  for (const minutes of [0, 1, 7, 15, 40]) {
    out[`sleep_${minutes}_${m}`] = [hex(G.PrepareStandbyBuffer(device(METHODS[m], 0), minutes))];
  }

  for (const p of [0, 2]) {
    const b = Buffer.alloc(64);
    G.PrepareProfileUpdateBuffer2(b, device(METHODS[m], 0), "p" + p);
    out[`profile_${p}_${m}`] = [hex(b)];
  }
}

console.log(JSON.stringify(out, null, 1));
