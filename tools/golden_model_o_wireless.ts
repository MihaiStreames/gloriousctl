// model o wireless: runs glorious core's packet builders on fixed inputs
// usage: bun tools/golden_model_o_wireless.ts <out/main/index.js> > tests/golden/model_o_wireless.json
import { device, hex, load, rgb } from "./core";

const { build } = load(process.argv[2]);
const fns = [
  "PrepareChangeProfileBuffer$1",
  "PrepareLEDEffectAndColorsBuffer",
  "PrepareLEDBrightnessWiredBuffer",
  "PrepareLEDBrightnessWirelessBuffer",
  "PrepareDPIStagesBuffer",
  "PrepareDPIColorsBuffer",
  "DataCalibrationArray",
  "DataPollingRateArray",
  "DataDebounceArray",
  "PrepareMotionSyncBuffer",
  "PrepareSetActiveDPIStagesBuffer",
  "PrepareDPIStagesForDeviceBuffer",
  "PrepareDPIColorsForDeviceBuffer",
  "PrepareDPICalibrationForDeviceBuffer",
  "PreparePollingRateDeviceBuffer",
  "PrepareDebounceDeviceBuffer",
  "PrepareMotionSyncDeviceBuffer",
  "PrepareBatteryStatsBuffer",
  "PrepareReadFWVersionBuffer",
];
const G = build(
  ["const LEDEffectBufferValue$1 = {", ...fns.map((f) => `function ${f}(`)],
  fns,
  ["PresetLightingEffectIdentifier", "PresetLightingEffectIdentifier_Mouse", "DeviceProductIdentifier"],
);

// hidapi pads every feature report to the 65 bytes the device declares
const pad = (b: Buffer) => hex(Buffer.concat([b, Buffer.alloc(65 - b.length)]));
const PRODUCT = "ModelOWireless";
const out: Record<string, string[]> = {};

const lightingCases = [
  { name: "breathing3", profile: 0, effect: "Breathing", colors: ["ff0000", "00ff00", "0000ff"], speed: 63, brightness: 3, wireless: 100 },
  { name: "seamless", profile: 1, effect: "SeamlessBreathing", colors: ["00ff00"], speed: 50, brightness: 60, wireless: null },
  { name: "rave", profile: 2, effect: "Rave", colors: [], speed: 100, brightness: 60, wireless: null },
  { name: "wave", profile: 0, effect: "Wave", colors: ["123456"], speed: 0, brightness: 100, wireless: 0 },
  { name: "solid6", profile: 2, effect: "NormallyOn", colors: ["010203", "040506", "070809", "0a0b0c", "0d0e0f", "101112"], speed: 0, brightness: 0, wireless: 47 },
  { name: "off", profile: 0, effect: "LEDOFF", colors: [], speed: 100, brightness: 100, wireless: null },
];

for (const c of lightingCases) {
  const state = {
    effectIdentifier: c.effect,
    colors: c.colors.map(rgb),
    speed: c.speed,
    brightness: c.brightness,
    wirelessBrightness: c.wireless ?? c.brightness,
    separateWiredAndWirelessBrightness: c.wireless != null,
  };

  const dev = device("Reciever", c.profile, {}, PRODUCT);
  const bufs = [Buffer.alloc(65), Buffer.alloc(65), Buffer.alloc(65)];

  G.PrepareLEDEffectAndColorsBuffer(dev, bufs[0], state);
  G.PrepareLEDBrightnessWiredBuffer(bufs[1], state);
  G.PrepareLEDBrightnessWirelessBuffer(bufs[2], state);

  out[`lighting_${c.name}`] = bufs.map(pad);
}

const perfCases = [
  { name: "default", profile: 0, active: 2, polling: 1000, lod: 2, debounce: 2,
    stages: [[400, "#FFA40D"], [800, "#26B4FF"], [1600, "#FF2626"], [3200, "#18B30A"]] },
  { name: "six", profile: 1, active: 4, polling: 500, lod: 1, debounce: 16,
    stages: [[100, "#010203"], [850, "#040506"], [12800, "#070809"], [19000, "#0A0B0C"], [5000, "#0D0E0F"], [1650, "#101112"]] },
  { name: "two", profile: 2, active: 1, polling: 250, lod: 1, debounce: 8,
    stages: [[400, "#FFFFFF"], [19000, "#000000"]] },
  { name: "one", profile: 2, active: 0, polling: 125, lod: 1, debounce: 0, stages: [[1600, "#FFFFFF"]] },
];

const perfSteps = [
  "PrepareDPIStagesForDeviceBuffer",
  "PrepareDPIColorsForDeviceBuffer",
  "PrepareDPICalibrationForDeviceBuffer",
  "PrepareSetActiveDPIStagesBuffer",
  "PreparePollingRateDeviceBuffer",
  "PrepareDebounceDeviceBuffer",
  "PrepareMotionSyncDeviceBuffer",
];

for (const c of perfCases) {
  const state = {
    DpiStage: c.stages.map(([value, color]) => ({ value, color })),
    dpiSelectIndex: c.active,
    pollingrate: c.polling,
    LodValue: c.lod,
    DebounceValue: c.debounce,
    MotionSyncFlag: false,
  };

  const dev = device("Reciever", c.profile, {}, PRODUCT);

  out[`perf_${c.name}`] = perfSteps.map((f) => {
    const b = Buffer.alloc(65);
    G[f](dev, b, state);
    return pad(b);
  });
}

for (const p of [0, 2]) {
  const b = Buffer.alloc(8);
  G.PrepareChangeProfileBuffer$1(device("Reciever", 0, {}, PRODUCT), b, "p" + p);
  out[`profile_${p}`] = [pad(b)];
}

const battery = Buffer.alloc(7);
G.PrepareBatteryStatsBuffer(battery);
out["battery_query"] = [pad(battery)];

for (const [name, method] of [["usb", "USB"], ["dongle", "Reciever"]]) {
  const b = Buffer.alloc(7);
  G.PrepareReadFWVersionBuffer(b, device(method, 0, {}, PRODUCT));
  out[`firmware_query_${name}`] = [pad(b)];
}

console.log(JSON.stringify(out, null, 1));
