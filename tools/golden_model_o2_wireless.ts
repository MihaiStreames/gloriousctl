// usage: bun tools/golden_model_o2_wireless.ts index.js > tests/golden/model_o2_wireless.json

import { build, device, hex, METHODS, print, rgb } from "./core";

const core = build(
  ["PreparePresetEffectBuffers", "PrepareProfileUpdateBuffer2", "PreparePerformanceBuffers2", "PrepareStandbyBuffer"],
  ["const LEDEffectBufferData = {", "const STANDBY_DISABLED_BYTE = 255;\nconst STANDBY_MAX_MINUTES = 15;"],
  ["PresetLightingEffectIdentifier"],
);

// prettier-ignore
const lightingCases = [
  { name: "breathing3", profile: 0, effect: "Breathing", speed: 63, brightness: 3, wireless: 100,
    colors: ["ff0000", "00ff00", "0000ff"] },
  { name: "glorious", profile: 1, effect: "GloriousMode", speed: 50, brightness: 60, wireless: null,
    colors: ["ff0000"] },
  { name: "solid6", profile: 2, effect: "NormallyOn", speed: 0, brightness: 0, wireless: 47,
    colors: ["010203", "040506", "070809", "0a0b0c", "0d0e0f", "101112"] },
  { name: "dim1", profile: 0, effect: "NormallyOn", speed: 4, brightness: 1, wireless: 4,
    colors: ["ff0000"] },
  { name: "dim5", profile: 0, effect: "NormallyOn", speed: 5, brightness: 5, wireless: 0,
    colors: ["ff0000"] },
  { name: "off", profile: 0, effect: "LEDOFF", speed: 100, brightness: 100, wireless: null,
    colors: [] },
];

// prettier-ignore
const perfCases = [
  { name: "default", profile: 0, active: 2, polling: 1000, lod: 1, debounce: 2, motionSync: false,
    stages: [[400, "#FFA40D"], [800, "#26B4FF"], [1600, "#FF2626"], [3200, "#18B30A"]] },
  { name: "six", profile: 1, active: 4, polling: 500, lod: 2, debounce: 16, motionSync: true,
    stages: [[100, "#010203"], [850, "#040506"], [12800, "#070809"],
             [19950, "#0A0B0C"], [26000, "#0D0E0F"], [5000, "#101112"]] },
  { name: "polling250", profile: 0, active: 0, polling: 250, lod: 1, debounce: 2, motionSync: false,
    stages: [[1600, "#FFFFFF"]] },
  { name: "one", profile: 2, active: 0, polling: 125, lod: 1, debounce: 0, motionSync: false,
    stages: [[1600, "#FFFFFF"]] },
];

print(["ModelO2Wireless", "ModelO2MiniWireless", "ModelD2Wireless"], (product) => {
  const golden: Record<string, string[]> = {};

  for (const lighting of lightingCases) {
    for (const [transport, method] of Object.entries(METHODS)) {
      const extra = {
        presetLightingState: {
          effectIdentifier: lighting.effect,
          colors: lighting.colors.map(rgb),
          speed: lighting.speed,
          brightness: lighting.brightness,
          wirelessBrightness: lighting.wireless ?? lighting.brightness,
          separateWiredAndWirelessBrightness: lighting.wireless !== null,
        },
      };

      const packets = [Buffer.alloc(64), Buffer.alloc(64), Buffer.alloc(64)];
      core.PreparePresetEffectBuffers(...packets, device(method, lighting.profile, extra, product));

      // over the cable the lighting fits in the first packet
      golden[`lighting_${lighting.name}_${transport}`] = (transport === "usb" ? packets.slice(0, 1) : packets).map(hex);
    }
  }

  for (const perf of perfCases) {
    for (const [transport, method] of Object.entries(METHODS)) {
      const state = {
        DpiStage: perf.stages.map(([value, color]) => ({ value, color })),
        dpiSelectIndex: perf.active,
        pollingrate: perf.polling,
        LodValue: perf.lod,
        DebounceValue: perf.debounce,
        MotionSyncFlag: perf.motionSync,
      };

      const packets = core.PreparePerformanceBuffers2(device(method, perf.profile, {}, product), state);
      golden[`perf_${perf.name}_${transport}`] = packets.map(hex);
    }
  }

  for (const [transport, method] of Object.entries(METHODS)) {
    for (const minutes of [0, 1, 7, 15, 40]) {
      golden[`sleep_${minutes}_${transport}`] = [
        hex(core.PrepareStandbyBuffer(device(method, 0, {}, product), minutes)),
      ];
    }

    for (const profile of [0, 2]) {
      const packet = Buffer.alloc(64);
      core.PrepareProfileUpdateBuffer2(packet, device(method, 0, {}, product), `p${profile}`);
      golden[`profile_${profile}_${transport}`] = [hex(packet)];
    }
  }

  return golden;
});
