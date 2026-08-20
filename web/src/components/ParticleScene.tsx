import { useRef, useMemo, useEffect } from "react";
import { Canvas, useFrame, useThree } from "@react-three/fiber";
import * as THREE from "three";

const PARTICLE_COUNT = 200;
const AMBER = new THREE.Color(0xf5a623);
const DIM_AMBER = new THREE.Color(0x6b4a0a);
const GREEN = new THREE.Color(0x34d399);

function Particles() {
  const ref = useRef<THREE.Points>(null);
  const mouse = useRef({ x: 0, y: 0 });
  const { viewport } = useThree();

  const { geometry, speeds } = useMemo(() => {
    const pos = new Float32Array(PARTICLE_COUNT * 3);
    const col = new Float32Array(PARTICLE_COUNT * 3);
    const spd = new Float32Array(PARTICLE_COUNT);
    for (let i = 0; i < PARTICLE_COUNT; i++) {
      pos[i * 3] = (Math.random() - 0.5) * 50;
      pos[i * 3 + 1] = (Math.random() - 0.5) * 50;
      pos[i * 3 + 2] = (Math.random() - 0.5) * 25;
      spd[i] = 0.2 + Math.random() * 0.8;
      const c = Math.random() > 0.15 ? (Math.random() > 0.5 ? AMBER : DIM_AMBER) : GREEN;
      col[i * 3] = c.r;
      col[i * 3 + 1] = c.g;
      col[i * 3 + 2] = c.b;
    }
    const geo = new THREE.BufferGeometry();
    geo.setAttribute("position", new THREE.Float32BufferAttribute(pos, 3));
    geo.setAttribute("color", new THREE.Float32BufferAttribute(col, 3));
    return { geometry: geo, speeds: spd };
  }, []);

  useEffect(() => {
    return () => { geometry.dispose(); };
  }, [geometry]);

  useFrame(({ clock, pointer }) => {
    mouse.current.x += (pointer.x - mouse.current.x) * 0.05;
    mouse.current.y += (pointer.y - mouse.current.y) * 0.05;
    const t = clock.elapsedTime;
    const pts = ref.current;
    if (!pts) return;
    const pos = pts.geometry.attributes.position.array as Float32Array;
    for (let i = 0; i < PARTICLE_COUNT; i++) {
      pos[i * 3 + 1] += Math.sin(t * speeds[i] + i) * 0.008;
      pos[i * 3] += Math.cos(t * speeds[i] * 0.5 + i) * 0.006;
    }
    pts.geometry.attributes.position.needsUpdate = true;
    // Autonomous cinematic rotation + subtle mouse enhancement
    pts.rotation.y = t * 0.12 + Math.sin(t * 0.15) * 0.3 + mouse.current.x * 0.15;
    pts.rotation.x = Math.sin(t * 0.1) * 0.2 + Math.cos(t * 0.07) * 0.1 + mouse.current.y * 0.1;
  });

  const size = viewport.width > 10 ? 0.18 : 0.25;

  return (
    <points ref={ref} geometry={geometry}>
      <pointsMaterial
        size={size}
        vertexColors
        transparent
        opacity={0.85}
        sizeAttenuation
        depthWrite={false}
      />
    </points>
  );
}

export default function ParticleScene() {
  return (
    <Canvas
      camera={{ position: [0, 0, 28], fov: 60 }}
      style={{ position: "absolute", inset: 0 }}
      gl={{ alpha: true, antialias: true }}
      dpr={[1, 2]}
    >
      <Particles />
    </Canvas>
  );
}
