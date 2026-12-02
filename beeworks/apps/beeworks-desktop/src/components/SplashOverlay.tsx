import { useEffect, useState } from "react";
import logoUrl from "../assets/logo.jpg";

interface Props {
  onDismiss: () => void;
}

export function SplashOverlay({ onDismiss }: Props) {
  const [progress, setProgress] = useState(25);

  useEffect(() => {
    const t1 = window.setTimeout(() => setProgress(74), 180);
    const t2 = window.setTimeout(() => setProgress(100), 420);
    const t3 = window.setTimeout(() => onDismiss(), 760);
    return () => {
      window.clearTimeout(t1);
      window.clearTimeout(t2);
      window.clearTimeout(t3);
    };
  }, [onDismiss]);

  return (
    <div className="splash-backdrop" onClick={onDismiss} role="dialog" aria-label="BeeWorks Splash">
      <div className="splash-card" onClick={(e) => e.stopPropagation()}>
        <div className="splash-header">
          <img className="splash-logo" src={logoUrl} alt="BeeWorks" />
          <div>
            <div
              style={{
                fontFamily: "var(--font-display)",
                fontSize: 28,
                fontWeight: 700,
                letterSpacing: "-0.02em",
                color: "var(--ink-primary)",
              }}
            >
              Bee<span style={{ color: "var(--gold-primary)", fontWeight: 500 }}>Works</span>
            </div>
            <div className="mono" style={{ fontSize: 12, color: "var(--ink-muted)" }}>
              v0.1.0 · Clean-Room Laser CAD/CAM Engine
            </div>
          </div>
          <svg
            width="86"
            height="64"
            viewBox="0 0 86 64"
            style={{ marginLeft: "auto", opacity: 0.7 }}
            aria-hidden="true"
          >
            <polygon points="28,8 42,1 56,8 56,24 42,31 28,24" fill="none" stroke="#2A2E37" strokeWidth="1" />
            <polygon points="14,32 28,25 42,32 42,48 28,55 14,48" fill="none" stroke="#2A2E37" strokeWidth="1" />
            <polygon points="42,32 56,25 70,32 70,48 56,55 42,48" fill="none" stroke="#2A2E37" strokeWidth="1" />
          </svg>
        </div>

        <div
          style={{
            display: "flex",
            justifyContent: "space-between",
            fontSize: 12,
            color: "var(--ink-secondary)",
          }}
        >
          <span>Inicializando motor vetorial e perfil PhSoft34...</span>
          <span className="mono" style={{ color: "var(--gold-hover)" }}>
            {progress}%
          </span>
        </div>
        <div className="splash-track">
          <div className="splash-fill" style={{ width: `${progress}%` }} />
        </div>
      </div>
    </div>
  );
}
