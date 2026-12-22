import { useEffect, useRef } from 'react';

interface DynamicMeshCanvasProps {
  colors: [string, string, string, string];
  paused?: boolean;
  reducedTransparency?: boolean;
}

const VERT_SHADER = `#version 300 es
in vec2 a_pos;
out vec2 v_uv;
void main() {
  v_uv = a_pos * 0.5 + 0.5;
  gl_Position = vec4(a_pos, 0.0, 1.0);
}`;

const FRAG_SHADER = `#version 300 es
precision mediump float;
in vec2 v_uv;
uniform float u_time;
uniform vec3 u_c0;
uniform vec3 u_c1;
uniform vec3 u_c2;
uniform vec3 u_c3;
out vec4 outColor;

void main() {
  vec2 uv = v_uv;
  float t = u_time * 0.16;
  vec2 p0 = vec2(0.25 + 0.22 * sin(t * 1.1), 0.30 + 0.20 * cos(t * 0.9));
  vec2 p1 = vec2(0.76 + 0.18 * cos(t * 0.8), 0.28 + 0.22 * sin(t * 1.2));
  vec2 p2 = vec2(0.30 + 0.20 * cos(t * 1.3), 0.78 + 0.18 * sin(t * 0.7));
  vec2 p3 = vec2(0.74 + 0.20 * sin(t * 0.7), 0.75 + 0.20 * cos(t * 1.1));

  float w0 = 1.0 / (0.18 + pow(distance(uv, p0), 2.1));
  float w1 = 1.0 / (0.18 + pow(distance(uv, p1), 2.1));
  float w2 = 1.0 / (0.18 + pow(distance(uv, p2), 2.1));
  float w3 = 1.0 / (0.18 + pow(distance(uv, p3), 2.1));

  vec3 col = (u_c0 * w0 + u_c1 * w1 + u_c2 * w2 + u_c3 * w3) / (w0 + w1 + w2 + w3);
  // Subtle filmic vignette for high-contrast Apple Music lyric legibility
  float vignette = smoothstep(1.15, 0.25, distance(uv, vec2(0.5)));
  col *= mix(0.68, 0.96, vignette);
  outColor = vec4(col, 1.0);
}`;

function hexToRgb(hex: string): [number, number, number] {
  const clean = hex.replace('#', '');
  const n = Number.parseInt(clean, 16);
  return [((n >> 16) & 255) / 255, ((n >> 8) & 255) / 255, (n & 255) / 255];
}

export function DynamicMeshCanvas({
  colors,
  paused = false,
  reducedTransparency = false,
}: DynamicMeshCanvasProps) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);

  useEffect(() => {
    if (reducedTransparency || paused || window.matchMedia?.('(prefers-reduced-motion: reduce)').matches) return;
    const canvas = canvasRef.current;
    if (!canvas) return;
    const gl = canvas.getContext('webgl2', { antialias: false, powerPreference: 'low-power' });
    if (!gl) return;

    const compile = (type: number, source: string) => {
      const shader = gl.createShader(type);
      if (!shader) return null;
      gl.shaderSource(shader, source);
      gl.compileShader(shader);
      if (gl.getShaderParameter(shader, gl.COMPILE_STATUS)) return shader;
      gl.deleteShader(shader);
      return null;
    };

    const vs = compile(gl.VERTEX_SHADER, VERT_SHADER);
    const fs = compile(gl.FRAGMENT_SHADER, FRAG_SHADER);
    if (!vs || !fs) {
      if (vs) gl.deleteShader(vs);
      if (fs) gl.deleteShader(fs);
      return;
    }

    const program = gl.createProgram();
    if (!program) { gl.deleteShader(vs); gl.deleteShader(fs); return; }
    gl.attachShader(program, vs);
    gl.attachShader(program, fs);
    gl.linkProgram(program);
    gl.deleteShader(vs);
    gl.deleteShader(fs);
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) { gl.deleteProgram(program); return; }
    gl.useProgram(program);

    const buf = gl.createBuffer();
    if (!buf) { gl.deleteProgram(program); return; }
    gl.bindBuffer(gl.ARRAY_BUFFER, buf);
    gl.bufferData(
      gl.ARRAY_BUFFER,
      new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]),
      gl.STATIC_DRAW,
    );
    const loc = gl.getAttribLocation(program, 'a_pos');
    gl.enableVertexAttribArray(loc);
    gl.vertexAttribPointer(loc, 2, gl.FLOAT, false, 0, 0);

    const uTime = gl.getUniformLocation(program, 'u_time');
    const cLocs = [0, 1, 2, 3].map((i) => gl.getUniformLocation(program, `u_c${i}`));
    colors.forEach((hex, idx) => {
      const [r, g, b] = hexToRgb(hex);
      gl.uniform3f(cLocs[idx], r, g, b);
    });

    let rafId = 0;
    const start = performance.now();
    const render = (now: number) => {
      if (document.hidden || paused) {
        rafId = 0;
        return;
      }
      // Keep canvas low-res (320x180) and smoothly upscaled by GPU for near-zero GPU overhead
      if (canvas.width !== 320 || canvas.height !== 180) {
        canvas.width = 320;
        canvas.height = 180;
        gl.viewport(0, 0, 320, 180);
      }
      gl.uniform1f(uTime, (now - start) / 1000);
      gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
      rafId = requestAnimationFrame(render);
    };

    const onVisibility = () => {
      if (document.hidden) { cancelAnimationFrame(rafId); rafId = 0; }
      else if (!rafId && !paused) { rafId = requestAnimationFrame(render); }
    };
    document.addEventListener('visibilitychange', onVisibility);
    rafId = requestAnimationFrame(render);

    return () => {
      cancelAnimationFrame(rafId);
      document.removeEventListener('visibilitychange', onVisibility);
      gl.deleteBuffer(buf);
      gl.deleteProgram(program);
    };
  }, [colors, paused, reducedTransparency]);

  if (reducedTransparency) {
    return (
      <div
        className="absolute inset-0"
        style={{
          background: `linear-gradient(135deg, ${colors[0]}, ${colors[2]})`,
        }}
      />
    );
  }

  return (
    <canvas
      ref={canvasRef}
      aria-hidden="true"
      className="absolute inset-0 h-full w-full object-cover"
      style={{
        background: `radial-gradient(circle at 25% 30%, ${colors[0]}, transparent 60%), radial-gradient(circle at 75% 70%, ${colors[1]}, ${colors[3]})`,
      }}
    />
  );
}
