export function qualityRecord(name, quality) {
  if (quality === 'low') return { nightly: `${name}-low-nightly`, stable: `${name}-low-stable` };
}

export default {
  name: 'nfs-most-wanted-exact3',
  package: 'nfs-most-wanted-exact3',
  title: 'NFS Most Wanted (Exact 3)',
  tier: 'capabilities',
  get record() { return qualityRecord(this.name, process.env.EXACT_3D_QUALITY); },
  html: 'web/index.html',
  seed: 2005,
  shaders: 'lit 3D Rockport boulevard pursuit with BMW M3 GTR, Rockport PD strobe lamps, nitro flame, shadows and post FX in fixture.wasm',
  start: options => ({ paused: !!options.paused, max_speed: options.max_speed ?? 320 }),
  keys: {
    ArrowLeft: 'left', KeyA: 'left',
    ArrowRight: 'right', KeyD: 'right',
    ArrowUp: 'forward', KeyW: 'forward',
    ArrowDown: 'back', KeyS: 'back',
    ShiftLeft: 'nitro', KeyN: 'nitro',
    Space: 'mood',
  },
  namesHeld: {
    nightly: ['Args', 'Atmosphere', 'Entity', 'Environment', 'Fill', 'Grade', 'Lamp', 'Pose', 'Quat', 'Solid', 'Spot', 'ToneMap', 'Vec3', 'Vignette'],
    stable: ['Args', 'Atmosphere', 'Entity', 'Environment', 'Fill', 'Grade', 'Lamp', 'Mood', 'Pose', 'Quat', 'SkyMood', 'Solid', 'Spot', 'ToneMap', 'Vec3', 'Vignette', 'WorldPose'],
  },
  allowances: {
    stable: process.env.EXACT_3D_QUALITY === 'low'
      ? { sort: 4_091 }
      : { sort: 16_384, float: 18_787 },
  },
};
