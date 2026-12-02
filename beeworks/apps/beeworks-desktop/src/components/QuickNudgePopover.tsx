import { useEffect, useRef, useState } from "react";
import { IconNudge } from "./Icons";
import type { UnitMode } from "../types/beeworks";

interface Props {
  open: boolean;
  anchorPx: { x: number; y: number };
  nudgeMm: number;
  unitMode: UnitMode;
  onCommitNudge: (nextMm: number) => void;
  onCommitAndMove: (nextMm: number, arrowKey: "ArrowLeft" | "ArrowRight" | "ArrowUp" | "ArrowDown", shiftKey: boolean, ctrlKey: boolean) => void;
  onClose: () => void;
}

export function parseDistanceToMm(raw: string, defaultUnit: UnitMode): number | null {
  const cleaned = raw.trim().toLowerCase().replace(/,/g, ".");
  if (!cleaned) return null;
  let multiplier = defaultUnit === "cm" ? 10 : 1;
  let numStr = cleaned;
  if (cleaned.endsWith("cm")) {
    multiplier = 10;
    numStr = cleaned.slice(0, -2).trim();
  } else if (cleaned.endsWith("mm")) {
    multiplier = 1;
    numStr = cleaned.slice(0, -2).trim();
  }
  const val = Number(numStr);
  if (!Number.isFinite(val) || val <= 0) return null;
  return val * multiplier;
}

export function QuickNudgePopover({
  open,
  anchorPx,
  nudgeMm,
  unitMode,
  onCommitNudge,
  onCommitAndMove,
  onClose,
}: Props) {
  const factor = unitMode === "cm" ? 0.1 : 1;
  const [text, setText] = useState((nudgeMm * factor).toFixed(2));
  const inputRef = useRef<HTMLInputElement | null>(null);
  const wrapRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!open) return;
    setText((nudgeMm * factor).toFixed(2));
    const id = window.setTimeout(() => {
      inputRef.current?.focus();
      inputRef.current?.select();
    }, 0);
    return () => window.clearTimeout(id);
  }, [open, nudgeMm, factor]);

  useEffect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent) => {
      if (wrapRef.current && !wrapRef.current.contains(e.target as Node)) {
        onClose();
      }
    };
    window.addEventListener("mousedown", onDown);
    return () => window.removeEventListener("mousedown", onDown);
  }, [open, onClose]);

  if (!open) return null;

  return (
    <div
      ref={wrapRef}
      className="quick-nudge-popover"
      style={{
        left: `${Math.max(32, anchorPx.x)}px`,
        top: `${Math.max(32, anchorPx.y)}px`,
      }}
      onMouseDown={(e) => e.stopPropagation()}
    >
      <IconNudge size={16} />
      <input
        ref={inputRef}
        type="text"
        inputMode="decimal"
        className="quick-nudge-input"
        value={text}
        onChange={(e) => setText(e.target.value)}
        onKeyDown={(e) => {
          e.stopPropagation();
          if (e.key === "Escape") {
            e.preventDefault();
            onClose();
            return;
          }
          if (e.key === "Enter" || e.code === "NumpadEnter") {
            e.preventDefault();
            const parsed = parseDistanceToMm(text, unitMode);
            if (parsed !== null) {
              onCommitNudge(parsed);
            }
            onClose();
            return;
          }
          if (
            e.key === "ArrowLeft" ||
            e.key === "ArrowRight" ||
            e.key === "ArrowUp" ||
            e.key === "ArrowDown"
          ) {
            e.preventDefault();
            const parsed = parseDistanceToMm(text, unitMode);
            const nextMm = parsed !== null ? parsed : nudgeMm;
            onCommitAndMove(nextMm, e.key, e.shiftKey, e.ctrlKey);
            onClose();
          }
        }}
        title="Digite a distância de deslocamento (ex: 5, 0,5 ou 1 cm)"
      />
      <span className="quick-nudge-unit">{unitMode}</span>
      <span className="quick-nudge-hint">←↑↓→ mover · Enter OK</span>
    </div>
  );
}
