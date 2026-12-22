export interface Cover {
  name: string;
  title: string;
  artist: string;
  draw(g: CanvasRenderingContext2D, s: number): void;
}

const font = (weight: number, px: number) => `${weight} ${px}px "Unbounded Variable", "Unbounded", system-ui, sans-serif`;

export const covers: Cover[] = [
  {
    name: "night-drive",
    title: "Night Drive",
    artist: "Lumen Club",
    draw(g, s) {
      const sky = g.createLinearGradient(0, 0, 0, s);
      sky.addColorStop(0, "#1a0638");
      sky.addColorStop(0.55, "#b0186b");
      sky.addColorStop(1, "#ff8a2a");
      g.fillStyle = sky;
      g.fillRect(0, 0, s, s);
      const sun = g.createLinearGradient(0, s * 0.22, 0, s * 0.72);
      sun.addColorStop(0, "#ffe46b");
      sun.addColorStop(1, "#ff2d7a");
      g.fillStyle = sun;
      g.beginPath();
      g.arc(s / 2, s * 0.5, s * 0.27, 0, Math.PI * 2);
      g.fill();
      g.fillStyle = "#1a0638";
      for (let i = 0; i < 7; i++) g.fillRect(0, s * (0.5 + i * 0.035), s, s * (0.004 + i * 0.003));
      g.fillStyle = "#12042a";
      g.fillRect(0, s * 0.74, s, s * 0.26);
      g.strokeStyle = "#ff5fae";
      g.lineWidth = s * 0.004;
      for (let i = -12; i <= 12; i++) {
        g.beginPath();
        g.moveTo(s / 2, s * 0.74);
        g.lineTo(s / 2 + i * s * 0.12, s);
        g.stroke();
      }
      for (let i = 1; i < 7; i++) {
        const y = s * 0.74 + s * 0.26 * (i / 7) ** 1.8;
        g.beginPath();
        g.moveTo(0, y);
        g.lineTo(s, y);
        g.stroke();
      }
      g.fillStyle = "#fff4e0";
      g.font = font(800, s * 0.085);
      g.textAlign = "center";
      g.fillText("NIGHT DRIVE", s / 2, s * 0.16);
    },
  },
  {
    name: "acid-303",
    title: "Acid 303",
    artist: "Squelch Theory",
    draw(g, s) {
      g.fillStyle = "#0b0f0a";
      g.fillRect(0, 0, s, s);
      const bands = ["#c6ff1a", "#00e0b0", "#0b0f0a", "#c6ff1a", "#1a6bff", "#0b0f0a"];
      g.save();
      g.translate(s / 2, s / 2);
      g.rotate(-Math.PI / 5);
      bands.forEach((c, i) => {
        g.fillStyle = c;
        g.fillRect(-s, -s * 0.75 + i * s * 0.26, s * 2, s * 0.15);
      });
      g.restore();
      g.fillStyle = "#c6ff1a";
      g.beginPath();
      g.arc(s * 0.72, s * 0.7, s * 0.17, 0, Math.PI * 2);
      g.fill();
      g.fillStyle = "#0b0f0a";
      g.beginPath();
      g.arc(s * 0.66, s * 0.66, s * 0.022, 0, Math.PI * 2);
      g.arc(s * 0.78, s * 0.66, s * 0.022, 0, Math.PI * 2);
      g.fill();
      g.lineWidth = s * 0.018;
      g.strokeStyle = "#0b0f0a";
      g.beginPath();
      g.arc(s * 0.72, s * 0.71, s * 0.09, 0.15 * Math.PI, 0.85 * Math.PI);
      g.stroke();
      g.fillStyle = "#f4ffe0";
      g.font = font(900, s * 0.2);
      g.textAlign = "left";
      g.fillText("303", s * 0.07, s * 0.27);
    },
  },
  {
    name: "ultraviolet",
    title: "Ultraviolet",
    artist: "Mirror Hall",
    draw(g, s) {
      g.fillStyle = "#0a0420";
      g.fillRect(0, 0, s, s);
      const blob = (x: number, y: number, r: number, c: string) => {
        const grad = g.createRadialGradient(x, y, 0, x, y, r);
        grad.addColorStop(0, c);
        grad.addColorStop(1, "transparent");
        g.fillStyle = grad;
        g.fillRect(0, 0, s, s);
      };
      blob(s * 0.3, s * 0.35, s * 0.55, "#6a2cff");
      blob(s * 0.75, s * 0.3, s * 0.45, "#ff3df2");
      blob(s * 0.55, s * 0.8, s * 0.5, "#1fd5ff");
      g.strokeStyle = "rgba(255,255,255,0.22)";
      g.lineWidth = s * 0.002;
      for (let i = 1; i < 12; i++) {
        g.beginPath();
        g.moveTo((i * s) / 12, 0);
        g.lineTo((i * s) / 12, s);
        g.moveTo(0, (i * s) / 12);
        g.lineTo(s, (i * s) / 12);
        g.stroke();
      }
      g.strokeStyle = "#ffffff";
      g.lineWidth = s * 0.012;
      for (let i = 0; i < 4; i++) {
        g.beginPath();
        g.arc(s / 2, s / 2, s * (0.1 + i * 0.07), 0, Math.PI * 2);
        g.stroke();
      }
      g.fillStyle = "#ffffff";
      g.font = font(700, s * 0.075);
      g.textAlign = "center";
      g.fillText("ULTRAVIOLET", s / 2, s * 0.92);
    },
  },
];

const SIZE = 1024;
const blobs = new Map<string, Promise<Blob>>();

function render(c: Cover): Promise<Blob> {
  let b = blobs.get(c.name);
  if (!b) {
    b = document.fonts.ready.then(() => {
      const canvas = document.createElement("canvas");
      canvas.width = canvas.height = SIZE;
      c.draw(canvas.getContext("2d")!, SIZE);
      return new Promise<Blob>((res, rej) => canvas.toBlob((blob) => (blob ? res(blob) : rej(new Error(`cover ${c.name}`))), "image/png"));
    });
    blobs.set(c.name, b);
  }
  return b;
}

export async function png(c: Cover): Promise<Uint8Array> {
  return new Uint8Array(await (await render(c)).arrayBuffer());
}

export async function url(c: Cover): Promise<string> {
  return URL.createObjectURL(await render(c));
}
