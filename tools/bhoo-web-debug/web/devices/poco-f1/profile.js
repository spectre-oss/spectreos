export default {
  width: 400,
  height: 832,
  screenRadius: 38,
  frameInsets: { top: 20, right: 18, bottom: 46, left: 17, radius: 46 },
  notch: {
    bounds: { x: 91, y: 0, width: 218, height: 32 },
    safeInsetTop: 32,
    vector: new URL('./notch.svg', import.meta.url).href,
    // The screen opening follows this edge from left to right.
    edge: 'H 91 C 100 0 99 7 101 13 C 102 23 107 32 117 32 H 283 C 293 32 298 23 299 13 C 301 7 300 0 309 0',
  },
  indicator: { x: 202, y: 867, diameter: 5 },
};
