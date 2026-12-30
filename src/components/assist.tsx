import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { ErrorState } from "@/components/common";
import { Button } from "@/components/ui/button";
import type { Inventory, NetworkKind, PhysicalStatus } from "@/ipc/model";
import { cn } from "@/lib/cn";
import { useT, type Text } from "@/lib/i18n";
import { useInventory } from "@/lib/inventory";
import { KEY_ROWS, OPTIONAL_KEYS, type Assist } from "@/lib/physical";
import { valueOf } from "@/lib/reading";

/** Reports a result the application established itself, as opposed to one the user confirms. */
export type OnAutomatic = (status: PhysicalStatus, note: string) => void;

export function AssistTool({ kind, itemId, onAutomatic }: { kind: Assist; itemId: string; onAutomatic: OnAutomatic }) {
  switch (kind) {
    case "screen":
      return <ScreenTest itemId={itemId} />;
    case "keyboard":
      return <KeyboardTest onAutomatic={onAutomatic} />;
    case "touchpad":
      return <TouchpadTest onAutomatic={onAutomatic} />;
    case "speaker":
      return <SpeakerTest />;
    case "microphone":
      return <MicrophoneTest />;
    case "camera":
      return <CameraTest />;
    case "wifi":
      return <AdapterTest kind="wi_fi" onAutomatic={onAutomatic} />;
    case "bluetooth":
      return <AdapterTest kind="bluetooth" onAutomatic={onAutomatic} />;
  }
}

const SCREENS: Record<string, string[]> = {
  dead_pixels: ["#000000", "#ffffff", "#ff0000", "#00ff00", "#0000ff"],
  colors: ["#ff0000", "#00ff00", "#0000ff", "#00ffff", "#ff00ff", "#ffff00", "linear-gradient(90deg,#000,#fff)"],
  uniformity: ["#808080", "#404040", "#c0c0c0", "#ffffff", "#101010"],
};

function ScreenTest({ itemId }: { itemId: string }) {
  const t = useT();
  const [step, setStep] = useState<number | null>(null);
  const [hint, setHint] = useState(true);
  const colors = SCREENS[itemId] ?? [];
  const running = step !== null;

  useEffect(() => {
    if (!running) return;
    const win = getCurrentWindow();
    void win.setFullscreen(true).catch(() => undefined);
    const move = (by: number) =>
      setStep((s) => {
        if (s === null) return null;
        const next = s + by;
        return next >= colors.length ? null : Math.max(0, next);
      });
    const onKey = (e: KeyboardEvent) => {
      e.preventDefault();
      if (e.key === "Escape") setStep(null);
      else if (e.key === "ArrowLeft") move(-1);
      else if (e.key === "ArrowRight" || e.key === " " || e.key === "Enter") move(1);
    };
    const timer = setTimeout(() => setHint(false), 2500);
    window.addEventListener("keydown", onKey);
    return () => {
      clearTimeout(timer);
      window.removeEventListener("keydown", onKey);
      void win.setFullscreen(false).catch(() => undefined);
    };
  }, [running, colors.length]);

  return (
    <>
      <Button
        variant="primary"
        onClick={() => {
          setHint(true);
          setStep(0);
        }}
      >
        {t("Fill the screen")}
      </Button>
      {running &&
        createPortal(
          <div
            role="presentation"
            className={cn("fixed inset-0 z-[100]", !hint && "cursor-none")}
            style={{ background: colors[step] }}
            onClick={() => setStep(step + 1 >= colors.length ? null : step + 1)}
          >
            {hint && (
              <p className="absolute bottom-10 left-1/2 -translate-x-1/2 rounded-md bg-black/80 px-4 py-2 text-white">
                {t("Click for the next color. Press Esc to stop.")}
              </p>
            )}
          </div>,
          document.body,
        )}
    </>
  );
}

function KeyboardTest({ onAutomatic }: { onAutomatic: OnAutomatic }) {
  const t = useT();
  const [seen, setSeen] = useState<ReadonlySet<string>>(new Set());
  const [active, setActive] = useState(false);
  const required = KEY_ROWS.flat().filter(([code]) => !OPTIONAL_KEYS.has(code));
  const missing = required.filter(([code]) => !seen.has(code));
  const done = active && missing.length === 0;

  useEffect(() => {
    if (!active) return;
    const onKey = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      setSeen((s) => new Set(s).add(e.code));
    };
    window.addEventListener("keydown", onKey, true);
    window.addEventListener("keyup", onKey, true);
    return () => {
      window.removeEventListener("keydown", onKey, true);
      window.removeEventListener("keyup", onKey, true);
    };
  }, [active]);

  const report = useRef(onAutomatic);
  useEffect(() => {
    report.current = onAutomatic;
  });
  useEffect(() => {
    if (done) report.current("passed", "All standard keys were detected.");
  }, [done]);

  return (
    <div>
      <div className="mb-3 flex items-center gap-3">
        <Button
          variant={active ? "outline" : "primary"}
          onClick={(e) => {
            e.currentTarget.blur();
            setActive(!active);
            if (!active) setSeen(new Set());
          }}
        >
          {t(active ? "Stop" : "Start key test")}
        </Button>
        {active && (
          <span className="text-muted">
            {missing.length === 0 ? t("Every standard key works.") : t("{n} keys left", { n: missing.length })}
          </span>
        )}
      </div>
      {active && (
        <div className="space-y-1" aria-hidden>
          {KEY_ROWS.map((row, i) => (
            <div key={i} className="flex gap-1">
              {row.map(([code, label, width = 1]) => (
                <span
                  key={code}
                  style={{ flex: width }}
                  className={cn(
                    "flex h-8 min-w-0 items-center justify-center truncate rounded border text-[13px]",
                    seen.has(code) ? "border-good bg-good-soft font-semibold text-good" : "bg-raised text-muted",
                  )}
                >
                  {label}
                </span>
              ))}
            </div>
          ))}
          <p className="pt-2 text-[13px] text-muted">
            {t("Fn, Print Screen and brightness keys cannot be detected by software. Try them by hand.")}
          </p>
        </div>
      )}
    </div>
  );
}

const TOUCH_STEPS = ["move", "left", "right", "scroll", "drag"] as const;
type TouchStep = (typeof TOUCH_STEPS)[number];
const TOUCH_TEXT: Record<TouchStep, Text> = {
  move: "Move",
  left: "Left click",
  right: "Right click",
  scroll: "Scroll",
  drag: "Drag",
};

function TouchpadTest({ onAutomatic }: { onAutomatic: OnAutomatic }) {
  const t = useT();
  const [seen, setSeen] = useState<ReadonlySet<TouchStep>>(new Set());
  const start = useRef<{ x: number; y: number } | null>(null);
  const mark = (step: TouchStep) => {
    if (seen.has(step)) return;
    const next = new Set(seen).add(step);
    setSeen(next);
    if (next.size === TOUCH_STEPS.length)
      onAutomatic("passed", "Move, click, right click, scroll and drag were detected.");
  };
  return (
    <div
      role="presentation"
      className="flex h-36 flex-wrap content-center items-center justify-center gap-2 rounded-lg border border-dashed bg-raised"
      onPointerMove={(e) => {
        mark("move");
        const s = start.current;
        if (s && Math.hypot(e.clientX - s.x, e.clientY - s.y) > 60) mark("drag");
      }}
      onPointerDown={(e) => {
        if (e.button === 0) start.current = { x: e.clientX, y: e.clientY };
      }}
      onPointerUp={() => (start.current = null)}
      onPointerLeave={() => (start.current = null)}
      onClick={() => mark("left")}
      onContextMenu={(e) => {
        e.preventDefault();
        mark("right");
      }}
      onWheel={() => mark("scroll")}
    >
      {TOUCH_STEPS.map((s) => (
        <span
          key={s}
          className={cn("rounded-md border bg-panel px-2.5 py-1", seen.has(s) && "border-good bg-good-soft text-good")}
        >
          {t(TOUCH_TEXT[s])}
        </span>
      ))}
    </div>
  );
}

function SpeakerTest() {
  const t = useT();
  const context = useRef<AudioContext | null>(null);
  useEffect(() => () => void context.current?.close(), []);
  const play = (pan: number, from: number, to: number, seconds: number) => {
    const ctx = (context.current ??= new AudioContext());
    const tone = ctx.createOscillator();
    const gain = ctx.createGain();
    const side = ctx.createStereoPanner();
    const now = ctx.currentTime;
    side.pan.value = pan;
    tone.frequency.setValueAtTime(from, now);
    tone.frequency.exponentialRampToValueAtTime(to, now + seconds);
    gain.gain.setValueAtTime(0, now);
    gain.gain.linearRampToValueAtTime(0.25, now + 0.05);
    gain.gain.setValueAtTime(0.25, now + seconds - 0.05);
    gain.gain.linearRampToValueAtTime(0, now + seconds);
    tone.connect(gain).connect(side).connect(ctx.destination);
    tone.start(now);
    tone.stop(now + seconds);
  };
  return (
    <div className="flex flex-wrap gap-2">
      <Button onClick={() => play(-1, 440, 440, 1.2)}>{t("Left")}</Button>
      <Button onClick={() => play(1, 440, 440, 1.2)}>{t("Right")}</Button>
      <Button onClick={() => play(0, 80, 10000, 6)}>{t("Low to high")}</Button>
    </div>
  );
}

function useMedia(constraints: MediaStreamConstraints) {
  const stream = useRef<MediaStream | null>(null);
  const [error, setError] = useState<unknown>(null);
  const [active, setActive] = useState<MediaStream | null>(null);
  const stop = () => {
    stream.current?.getTracks().forEach((track) => track.stop());
    stream.current = null;
    setActive(null);
  };
  useEffect(() => () => stream.current?.getTracks().forEach((track) => track.stop()), []);
  const start = async () => {
    setError(null);
    try {
      stream.current = await navigator.mediaDevices.getUserMedia(constraints);
      setActive(stream.current);
      return stream.current;
    } catch (e) {
      const name = e instanceof DOMException ? e.name : "";
      const text =
        name === "NotAllowedError"
          ? "Access was refused. Allow it when asked, or check Privacy settings in Windows."
          : name === "NotFoundError"
            ? "No device was found."
            : "The device could not be started. Another application may be using it.";
      setError(new Error(text));
      return null;
    }
  };
  return { active, error, start, stop };
}

function CameraTest() {
  const t = useT();
  const { active, error, start, stop } = useMedia({ video: true });
  return (
    <div className="space-y-3">
      <Button variant={active ? "outline" : "primary"} onClick={active ? stop : () => void start()}>
        {t(active ? "Stop" : "Start camera")}
      </Button>
      {error !== null && <ErrorState error={error} />}
      {active && (
        <video
          autoPlay
          muted
          playsInline
          ref={(el) => {
            if (el) el.srcObject = active;
          }}
          className="w-full max-w-md -scale-x-100 rounded-lg border"
        />
      )}
      <p className="text-[13px] text-muted">{t("The picture stays on this computer and is not saved.")}</p>
    </div>
  );
}

function MicrophoneTest() {
  const t = useT();
  const { active, error, start, stop } = useMedia({ audio: true });
  const [level, setLevel] = useState(0);
  const [recording, setRecording] = useState<string | null>(null);
  useEffect(
    () => () => {
      if (recording) URL.revokeObjectURL(recording);
    },
    [recording],
  );

  const record = async () => {
    const stream = await start();
    if (!stream) return;
    setRecording(null);
    const ctx = new AudioContext();
    const analyser = ctx.createAnalyser();
    ctx.createMediaStreamSource(stream).connect(analyser);
    const samples = new Float32Array(analyser.fftSize);
    const chunks: Blob[] = [];
    const recorder = new MediaRecorder(stream);
    const meter = setInterval(() => {
      analyser.getFloatTimeDomainData(samples);
      setLevel(Math.min(100, Math.max(...samples.map(Math.abs)) * 140));
    }, 80);
    recorder.ondataavailable = (e) => chunks.push(e.data);
    recorder.onstop = () => {
      clearInterval(meter);
      setLevel(0);
      void ctx.close();
      setRecording(URL.createObjectURL(new Blob(chunks, { type: recorder.mimeType })));
      stop();
    };
    recorder.start();
    setTimeout(() => recorder.state !== "inactive" && recorder.stop(), 5000);
  };

  return (
    <div className="space-y-3">
      <Button variant="primary" disabled={active !== null} onClick={record}>
        {t(active ? "Recording for 5 seconds" : "Record 5 seconds")}
      </Button>
      {error !== null && <ErrorState error={error} />}
      {active && (
        <div className="h-2 max-w-md overflow-hidden rounded-full bg-raised">
          <div className="h-full bg-accent transition-[width] duration-75" style={{ width: `${level}%` }} />
        </div>
      )}
      {recording && <audio controls src={recording} className="w-full max-w-md" />}
      <p className="text-[13px] text-muted">{t("The recording stays in memory and is discarded when you leave.")}</p>
    </div>
  );
}

export function adapterResult(
  inventory: Inventory,
  kind: NetworkKind,
): { status: PhysicalStatus; note: string } | null {
  const adapters = valueOf(inventory.network);
  if (!adapters) return null;
  const found = adapters.filter((a) => a.kind === kind);
  const connected = found.find((a) => a.connected);
  if (connected && kind === "wi_fi") return { status: "passed", note: `${connected.model} is connected.` };
  const first = found[0];
  if (!first)
    return {
      status: "concern",
      note: "Windows reports no such adapter. It may be missing, disabled or without a driver.",
    };
  if (kind === "bluetooth") return { status: "passed", note: `${first.model} is present. Pairing was not tested.` };
  return { status: "not_tested", note: `${first.model} is present but not connected to a network.` };
}

function AdapterTest({ kind, onAutomatic }: { kind: NetworkKind; onAutomatic: OnAutomatic }) {
  const t = useT();
  const { data } = useInventory();
  const result = data ? adapterResult(data, kind) : null;
  if (!result) return <p className="text-muted">{t("The adapter list could not be read on this computer.")}</p>;
  return (
    <div className="flex flex-wrap items-center gap-3">
      <p>{result.note}</p>
      <Button size="sm" onClick={() => onAutomatic(result.status, result.note)}>
        {t("Use this result")}
      </Button>
    </div>
  );
}
