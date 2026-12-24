// usage: bun tools/golden_model_o_wireless.ts index.js > tests/golden/model_o_wireless.json

import { build, device, hex, METHODS, print, rgb } from "./core";

const perfSteps = [
  "PrepareDPIStagesForDeviceBuffer",
  "PrepareDPIColorsForDeviceBuffer",
  "PrepareDPICalibrationForDeviceBuffer",
  "PrepareSetActiveDPIStagesBuffer",
  "PreparePollingRateDeviceBuffer",
  "PrepareDebounceDeviceBuffer",
  "PrepareMotionSyncDeviceBuffer",
];

const core = build(
  [
    "PrepareChangeProfileBuffer$1",
    "PrepareLEDEffectAndColorsBuffer",
    "PrepareLEDBrightnessWiredBuffer",
    "PrepareLEDBrightnessWirelessBuffer",
    ...perfSteps,
    "PrepareBatteryStatsBuffer",
    "PrepareReadFWVersionBuffer",
    // called by the ones above
    "PrepareDPIStagesBuffer",
    "PrepareDPIColorsBuffer",
    "DataCalibrationArray",
    "DataPollingRateArray",
    "DataDebounceArray",
    "PrepareMotionSyncBuffer",
  ],
  ["const LEDEffectBufferValue$1 = {"],
  ["PresetLightingEffectIdentifier", "PresetLightingEffectIdentifier_Mouse", "DeviceProductIdentifier"],
);

const PRODUCTS = [
  "ModelOWireless",
  "ModelOMinusWireless",
  "ModelOProWireless",
  "ModelDWireless",
  "ModelDMinusWireless",
  "ModelDProWireless",
  "SeriesOneProWireless",
];

const padded = (packet: Buffer) => hex(Buffer.concat([packet, Buffer.alloc(65 - packet.length)]));

// prettier-ignore
const lightingCases = [
  { name: "breathing3", profile: 0, effect: "Breathing", speed: 63, brightness: 3, wireless: 100,
    colors: ["ff0000", "00ff00", "0000ff"] },
  { name: "seamless", profile: 1, effect: "SeamlessBreathing", speed: 50, brightness: 60, wireless: null,
    colors: ["00ff00"] },
  { name: "rave", profile: 2, effect: "Rave", speed: 100, brightness: 60, wireless: null,
    colors: [] },
  { name: "wave", profile: 0, effect: "Wave", speed: 0, brightness: 100, wireless: 0,
    colors: ["123456"] },
  { name: "solid6", profile: 2, effect: "NormallyOn", speed: 0, brightness: 0, wireless: 47,
    colors: ["010203", "040506", "070809", "0a0b0c", "0d0e0f", "101112"] },
  { name: "off", profile: 0, effect: "LEDOFF", speed: 100, brightness: 100, wireless: null,
    colors: [] },
];

// prettier-ignore
const perfCases = [
  { name: "default", profile: 0, active: 2, polling: 1000, lod: 2, debounce: 2,
    stages: [[400, "#FFA40D"], [800, "#26B4FF"], [1600, "#FF2626"], [3200, "#18B30A"]] },
  { name: "six", profile: 1, active: 4, polling: 500, lod: 1, debounce: 16,
    stages: [[100, "#010203"], [850, "#040506"], [12800, "#070809"],
             [19000, "#0A0B0C"], [5000, "#0D0E0F"], [1650, "#101112"]] },
  { name: "two", profile: 2, active: 1, polling: 250, lod: 1, debounce: 8,
    stages: [[400, "#FFFFFF"], [19000, "#000000"]] },
  { name: "one", profile: 2, active: 0, polling: 125, lod: 1, debounce: 0,
    stages: [[1600, "#FFFFFF"]] },
];

print(PRODUCTS, (product) => {
  const golden: Record<string, string[]> = {};

  for (const lighting of lightingCases) {
    const state = {
      effectIdentifier: lighting.effect,
      colors: lighting.colors.map(rgb),
      speed: lighting.speed,
      brightness: lighting.brightness,
      wirelessBrightness: lighting.wireless ?? lighting.brightness,
      separateWiredAndWirelessBrightness: lighting.wireless !== null,
    };

    const mouse = device(METHODS.dongle, lighting.profile, {}, product);
    const [effect, wired, wireless] = [Buffer.alloc(65), Buffer.alloc(65), Buffer.alloc(65)];

    core.PrepareLEDEffectAndColorsBuffer(mouse, effect, state);
    core.PrepareLEDBrightnessWiredBuffer(wired, state);
    core.PrepareLEDBrightnessWirelessBuffer(wireless, state);

    golden[`lighting_${lighting.name}`] = [effect, wired, wireless].map(padded);
  }

  for (const perf of perfCases) {
    const state = {
      DpiStage: perf.stages.map(([value, color]) => ({ value, color })),
      dpiSelectIndex: perf.active,
      pollingrate: perf.polling,
      LodValue: perf.lod,
      DebounceValue: perf.debounce,
      MotionSyncFlag: false,
    };

    const mouse = device(METHODS.dongle, perf.profile, {}, product);

    golden[`perf_${perf.name}`] = perfSteps.map((step) => {
      const packet = Buffer.alloc(65);
      core[step](mouse, packet, state);
      return padded(packet);
    });
  }

  for (const profile of [0, 2]) {
    const packet = Buffer.alloc(8);
    core.PrepareChangeProfileBuffer$1(device(METHODS.dongle, 0, {}, product), packet, `p${profile}`);
    golden[`profile_${profile}`] = [padded(packet)];
  }

  const battery = Buffer.alloc(7);
  core.PrepareBatteryStatsBuffer(battery);
  golden.battery_query = [padded(battery)];

  for (const [transport, method] of Object.entries(METHODS)) {
    const packet = Buffer.alloc(7);
    core.PrepareReadFWVersionBuffer(packet, device(method, 0, {}, product));
    golden[`firmware_query_${transport}`] = [padded(packet)];
  }

  return golden;
});
