import { listen } from "@tauri-apps/api/event";

interface PillStatePayload {
  state: "hidden" | "recording" | "editing" | "processing" | "error";
  message: string;
}

const pill = document.getElementById("pill") as HTMLDivElement;
const dot = document.getElementById("indicator") as HTMLDivElement;
const spinner = document.getElementById("spinner") as HTMLDivElement;
const label = document.getElementById("label") as HTMLSpanElement;
const canvas = document.getElementById("wave") as HTMLCanvasElement;
const ctx = canvas.getContext("2d")!;

const BAR_COUNT = 13;
const barLevels = new Float32Array(BAR_COUNT).fill(0.1);
let targetLevel = 0.06;
let currentMode: PillStatePayload["state"] = "hidden";
let phase = 0;
let frame = 0;
const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)");

function applyState(payload: PillStatePayload) {
  currentMode = payload.state;
  pill.className = `pill ${payload.state}`;
  cancelAnimationFrame(frame);

  if (payload.state === "recording" || payload.state === "editing") {
    dot.classList.remove("hidden");
    spinner.classList.add("hidden");
    canvas.classList.remove("hidden");
    label.textContent = payload.message || (payload.state === "editing" ? "Voice Edit" : "Listening");
    targetLevel = 0.06;
    drawWaveform();
  } else if (payload.state === "processing") {
    dot.classList.add("hidden");
    spinner.classList.remove("hidden");
    canvas.classList.add("hidden");
    label.textContent = payload.message || "Polishing...";
  } else if (payload.state === "error") {
    dot.classList.remove("hidden");
    spinner.classList.add("hidden");
    canvas.classList.add("hidden");
    label.textContent = payload.message || "Error";
  }
}

function drawWaveform() {
  if (currentMode !== "recording" && currentMode !== "editing") return;
  if (!reducedMotion.matches) frame = requestAnimationFrame(drawWaveform);

  phase += 0.16;
  const w = canvas.width;
  const h = canvas.height;
  ctx.clearRect(0, 0, w, h);

  const barW = 3.4;
  const gap = 5.4;
  const totalW = BAR_COUNT * barW + (BAR_COUNT - 1) * gap;
  const startX = (w - totalW) / 2;
  const center = (BAR_COUNT - 1) / 2;
  const baseRgb = currentMode === "editing" ? "167, 139, 250" : "248, 113, 113";

  for (let i = 0; i < BAR_COUNT; i++) {
    const dist = Math.abs(i - center) / center;
    const envelope = Math.max(0.26, 1 - dist * 0.62);
    const waveMod = 0.72 + 0.28 * Math.sin(phase * 1.4 + i * 0.72);
    const desired = Math.max(0.08, Math.min(1, targetLevel * envelope * waveMod));
    const alpha = desired > barLevels[i] ? 0.45 : 0.2;
    barLevels[i] += (desired - barLevels[i]) * alpha;

    const bh = Math.max(4, barLevels[i] * (h - 4));
    const bx = startX + i * (barW + gap);
    const by = (h - bh) / 2;

    ctx.fillStyle = `rgba(${baseRgb}, ${0.68 + 0.32 * barLevels[i]})`;
    ctx.beginPath();
    ctx.roundRect(bx, by, barW, bh, barW / 2);
    ctx.fill();
  }

  targetLevel = Math.max(0.05, targetLevel * 0.91);
}

listen<PillStatePayload>("pill-state", (e) => applyState(e.payload));
listen<number>("audio-level", (e) => {
  targetLevel = Math.max(0.05, Math.min(1, e.payload));
});

reducedMotion.addEventListener("change", () => {
  cancelAnimationFrame(frame);
  drawWaveform();
});
