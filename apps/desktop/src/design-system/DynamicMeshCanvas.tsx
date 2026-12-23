import { useEffect, useRef } from 'react';

interface DynamicMeshCanvasProps {
  colors: [string, string, string, string];
  artworkUri?: string;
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
uniform float u_hasTex;
uniform sampler2D u_tex;
uniform vec3 u_c0;
uniform vec3 u_c1;
uniform vec3 u_c2;
uniform vec3 u_c3;
out vec4 outColor;

vec3 sampleFluidArtwork(vec2 uv, float t) {
  vec2 centered = uv - 0.5;
  float ang = t * 0.14;
  mat2 rot = mat2(cos(ang), -sin(ang), sin(ang), cos(ang));
  vec2 warped = rot * centered * 0.82 + 0.5;
  warped.x += 0.09 * sin(uv.y * 3.1 + t * 0.45);
  warped.y += 0.09 * cos(uv.x * 2.9 - t * 0.38);

  vec3 acc = vec3(0.0);
  acc += texture(u_tex, clamp(warped + vec2( 0.00,  0.00), 0.02, 0.98)).rgb * 0.24;
  acc += texture(u_tex, clamp(warped + vec2( 0.14,  0.09), 0.02, 0.98)).rgb * 0.19;
  acc += texture(u_tex, clamp(warped + vec2(-0.14,  0.11), 0.02, 0.98)).rgb * 0.19;
  acc += texture(u_tex, clamp(warped + vec2( 0.11, -0.14), 0.02, 0.98)).rgb * 0.19;
  acc += texture(u_tex, clamp(warped + vec2(-0.12, -0.12), 0.02, 0.98)).rgb * 0.19;

  // Boost chroma and deepen shadows so monochrome covers still radiate silky contrast
  float luma = dot(acc, vec3(0.299, 0.587, 0.114));
  vec3 vivid = mix(vec3(luma), acc, 1.55);
  return vivid;
}

void main() {
  vec2 uv = v_uv;
  float t = u_time * 0.18;
  vec2 p0 = vec2(0.24 + 0.24 * sin(t * 1.1), 0.28 + 0.22 * cos(t * 0.9));
  vec2 p1 = vec2(0.76 + 0.20 * cos(t * 0.8), 0.26 + 0.24 * sin(t * 1.2));
  vec2 p2 = vec2(0.28 + 0.22 * cos(t * 1.3), 0.78 + 0.20 * sin(t * 0.7));
  vec2 p3 = vec2(0.74 + 0.22 * sin(t * 0.7), 0.76 + 0.22 * cos(t * 1.1));

  float w0 = 1.0 / (0.16 + pow(distance(uv, p0), 2.0));
  float w1 = 1.0 / (0.16 + pow(distance(uv, p1), 2.0));
  float w2 = 1.0 / (0.16 + pow(distance(uv, p2), 2.0));
  float w3 = 1.0 / (0.16 + pow(distance(uv, p3), 2.0));
  vec3 mesh = (u_c0 * w0 + u_c1 * w1 + u_c2 * w2 + u_c3 * w3) / (w0 + w1 + w2 + w3);

  vec3 col = u_hasTex > 0.5 ? mix(mesh, sampleFluidArtwork(uv, t), 0.78) : mesh;

  // Add subtle silk caustic sheen + deep obsidian ambient curve so monochrome art never turns flat grey
  float ribbon = 0.5 + 0.5 * sin(uv.x * 4.2 + uv.y * 2.8 + t * 1.3) * cos(uv.y * 3.5 - t * 0.9);
  vec3 caustic = mix(vec3(0.06, 0.08, 0.14), vec3(0.22, 0.24, 0.32), ribbon);
  col = mix(col * 0.72, col * 0.92 + caustic * 0.36, 0.55);

  float vignette = smoothstep(1.22, 0.22, distance(uv, vec2(0.5)));
  col *= mix(0.42, 0.96, vignette);
  outColor = vec4(clamp(col, 0.03, 0.88), 1.0);
}`;

function hexToRgb(hex: string): [number, number, number] {
  const clean = hex.replace('#', '');
  const n = Number.parseInt(clean, 16);
  if (Number.isNaN(n)) return [0.18, 0.2, 0.28];
  return [((n >> 16) & 255) / 255, ((n >> 8) & 255) / 255, (n & 255) / 255];
}

export function DynamicMeshCanvas({
  colors,
  artworkUri,
  paused = false,
  reducedTransparency = false,
}: DynamicMeshCanvasProps) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const colorsKey = colors.join(',');

  useEffect(() => {
    if (reducedTransparency || window.matchMedia?.('(prefers-reduced-motion: reduce)').matches) return;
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
    if (!program) {
      gl.deleteShader(vs);
      gl.deleteShader(fs);
      return;
    }
    gl.attachShader(program, vs);
    gl.attachShader(program, fs);
    gl.linkProgram(program);
    gl.deleteShader(vs);
    gl.deleteShader(fs);
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
      gl.deleteProgram(program);
      return;
    }
    gl.useProgram(program);

    const buf = gl.createBuffer();
    if (!buf) {
      gl.deleteProgram(program);
      return;
    }
    gl.bindBuffer(gl.ARRAY_BUFFER, buf);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW);
    const loc = gl.getAttribLocation(program, 'a_pos');
    gl.enableVertexAttribArray(loc);
    gl.vertexAttribPointer(loc, 2, gl.FLOAT, false, 0, 0);

    const tex = gl.createTexture();
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 1, 1, 0, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array([32, 34, 44, 255]));

    const uTime = gl.getUniformLocation(program, 'u_time');
    const uHasTex = gl.getUniformLocation(program, 'u_hasTex');
    const uTex = gl.getUniformLocation(program, 'u_tex');
    gl.uniform1i(uTex, 0);
    gl.uniform1f(uHasTex, 0.0);

    const cLocs = [0, 1, 2, 3].map((i) => gl.getUniformLocation(program, `u_c${i}`));
    colorsKey.split(',').forEach((hex, idx) => {
      const [r, g, b] = hexToRgb(hex);
      gl.uniform3f(cLocs[idx], r, g, b);
    });

    let disposed = false;
    const drawFrame = (timeSec: number) => {
      if (canvas.width !== 320 || canvas.height !== 180) {
        canvas.width = 320;
        canvas.height = 180;
        gl.viewport(0, 0, 320, 180);
      }
      gl.uniform1f(uTime, timeSec);
      gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
    };

    if (artworkUri && typeof Image !== 'undefined') {
      const img = new Image();
      img.crossOrigin = 'anonymous';
      img.onload = () => {
        if (disposed) return;
        try {
          gl.activeTexture(gl.TEXTURE0);
          gl.bindTexture(gl.TEXTURE_2D, tex);
          gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, img);
          gl.uniform1f(uHasTex, 1.0);
          drawFrame(0);
        } catch {
          // Cross-origin restriction cleanly keeps 4-color fluid mesh.
        }
      };
      img.src = artworkUri;
    }

    let rafId = 0;
    const start = performance.now();
    // Always draw at least one crisp frame even when paused.
    drawFrame(0);

    const render = (now: number) => {
      if (document.hidden || paused) {
        rafId = 0;
        return;
      }
      drawFrame((now - start) / 1000);
      rafId = requestAnimationFrame(render);
    };

    const onVisibility = () => {
      if (document.hidden) {
        cancelAnimationFrame(rafId);
        rafId = 0;
      } else if (!rafId && !paused) {
        rafId = requestAnimationFrame(render);
      }
    };
    document.addEventListener('visibilitychange', onVisibility);
    if (!paused) {
      rafId = requestAnimationFrame(render);
    }

    return () => {
      disposed = true;
      cancelAnimationFrame(rafId);
      document.removeEventListener('visibilitychange', onVisibility);
      if (tex) gl.deleteTexture(tex);
      gl.deleteBuffer(buf);
      gl.deleteProgram(program);
    };
  }, [colorsKey, artworkUri, paused, reducedTransparency]);

  if (reducedTransparency) {
    return (
      <div
        className="absolute inset-0"
        style={{
          background: `linear-gradient(145deg, ${colors[0]}, #141418 75%)`,
        }}
      />
    );
  }

  return (
    <div className="absolute inset-0 overflow-hidden bg-[#101014]" aria-hidden="true">
      {/* Blurred real cover fallback underlay ensures instant rich atmosphere even before WebGL uploads texture */}
      {artworkUri && (
        <img
          src={artworkUri}
          alt=""
          className="absolute inset-0 h-full w-full scale-125 object-cover opacity-55 blur-[72px] saturate-[1.8] brightness-[0.55]"
        />
      )}
      <canvas
        ref={canvasRef}
        className="absolute inset-0 h-full w-full object-cover opacity-90"
        style={{
          background: `radial-gradient(circle at 22% 28%, ${colors[0]}, transparent 58%), radial-gradient(circle at 78% 74%, ${colors[1]}, #121218)`,
        }}
      />
      {/* Subtle dark specular vignette guaranteeing crisp Apple Music lyric contrast */}
      <div
        className="absolute inset-0"
        style={{
          background:
            'radial-gradient(ellipse at 30% 35%, rgba(255,255,255,0.06), transparent 55%), linear-gradient(180deg, rgba(8,8,12,0.38) 0%, rgba(8,8,12,0.22) 50%, rgba(8,8,12,0.52) 100%)',
        }}
      />
    </div>
  );
}
