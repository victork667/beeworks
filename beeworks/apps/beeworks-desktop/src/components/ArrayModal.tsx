import { useState } from "react";

interface Props {
  initialTab?: "rect" | "circular" | "offset";
  selectedCount: number;
  onApplyRect: (req: {
    count_x: number;
    count_y: number;
    offset_x_mm: number;
    offset_y_mm: number;
    dislocation_x_mm: number;
    dislocation_y_mm: number;
  }) => void;
  onApplyCircular: (req: {
    count: number;
    radius_mm: number;
    total_angle_deg: number;
    rotate_copies: boolean;
  }) => void;
  onApplyOffsetCopies: (req: {
    step_mm: number;
    copies: number;
    keep_original: boolean;
  }) => void;
  onClose: () => void;
}

export function ArrayModal({
  initialTab = "rect",
  selectedCount,
  onApplyRect,
  onApplyCircular,
  onApplyOffsetCopies,
  onClose,
}: Props) {
  const [tab, setTab] = useState<"rect" | "circular" | "offset">(initialTab);
  const [countX, setCountX] = useState(3);
  const [countY, setCountY] = useState(2);
  const [offsetX, setOffsetX] = useState(5);
  const [offsetY, setOffsetY] = useState(5);
  const [dislocX, setDislocX] = useState(0);
  const [dislocY, setDislocY] = useState(0);

  const [circCount, setCircCount] = useState(6);
  const [circRadius, setCircRadius] = useState(50);
  const [circAngle, setCircAngle] = useState(360);
  const [circRotate, setCircRotate] = useState(true);

  const [offDirection, setOffDirection] = useState<"out" | "in">("out");
  const [offStep, setOffStep] = useState(2);
  const [offCopies, setOffCopies] = useState(3);
  const [offKeepOrig, setOffKeepOrig] = useState(true);

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal-dialog" style={{ maxWidth: 470 }} onClick={(e) => e.stopPropagation()}>
        <div className="modal-header">
          <span>Matriz, Repetição &amp; Contorno ({selectedCount} sel.)</span>
          <button type="button" className="btn-secondary" onClick={onClose}>
            Fechar
          </button>
        </div>

        <div style={{ display: "flex", gap: 6, marginBottom: 12 }}>
          <button
            type="button"
            className={`btn-secondary ${tab === "rect" ? "active" : ""}`}
            style={{ flex: 1 }}
            onClick={() => setTab("rect")}
          >
            Grade Retangular
          </button>
          <button
            type="button"
            className={`btn-secondary ${tab === "circular" ? "active" : ""}`}
            style={{ flex: 1 }}
            onClick={() => setTab("circular")}
          >
            Matriz Circular
          </button>
          <button
            type="button"
            className={`btn-secondary ${tab === "offset" ? "active" : ""}`}
            style={{ flex: 1 }}
            onClick={() => setTab("offset")}
          >
            Contorno Múltiplo
          </button>
        </div>

        {tab === "rect" && (
          <div style={{ display: "grid", gap: 10 }}>
            <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 10 }}>
              <label style={{ display: "grid", gap: 4, fontSize: 11 }}>
                <span>Colunas (X)</span>
                <input
                  type="number"
                  min={1}
                  max={100}
                  className="prop-input"
                  value={countX}
                  onChange={(e) => setCountX(Math.max(1, Number(e.target.value) || 1))}
                />
              </label>
              <label style={{ display: "grid", gap: 4, fontSize: 11 }}>
                <span>Linhas (Y)</span>
                <input
                  type="number"
                  min={1}
                  max={100}
                  className="prop-input"
                  value={countY}
                  onChange={(e) => setCountY(Math.max(1, Number(e.target.value) || 1))}
                />
              </label>
              <label style={{ display: "grid", gap: 4, fontSize: 11 }}>
                <span>Folga Horizontal (mm)</span>
                <input
                  type="number"
                  step="0.5"
                  className="prop-input"
                  value={offsetX}
                  onChange={(e) => setOffsetX(Number(e.target.value) || 0)}
                />
              </label>
              <label style={{ display: "grid", gap: 4, fontSize: 11 }}>
                <span>Folga Vertical (mm)</span>
                <input
                  type="number"
                  step="0.5"
                  className="prop-input"
                  value={offsetY}
                  onChange={(e) => setOffsetY(Number(e.target.value) || 0)}
                />
              </label>
              <label style={{ display: "grid", gap: 4, fontSize: 11 }}>
                <span>Desloc. Tijolo X (mm)</span>
                <input
                  type="number"
                  step="0.5"
                  className="prop-input"
                  value={dislocX}
                  onChange={(e) => setDislocX(Number(e.target.value) || 0)}
                />
              </label>
              <label style={{ display: "grid", gap: 4, fontSize: 11 }}>
                <span>Desloc. Tijolo Y (mm)</span>
                <input
                  type="number"
                  step="0.5"
                  className="prop-input"
                  value={dislocY}
                  onChange={(e) => setDislocY(Number(e.target.value) || 0)}
                />
              </label>
            </div>
            <button
              type="button"
              className="btn-primary"
              disabled={selectedCount < 1}
              onClick={() => {
                onApplyRect({
                  count_x: countX,
                  count_y: countY,
                  offset_x_mm: offsetX,
                  offset_y_mm: offsetY,
                  dislocation_x_mm: dislocX,
                  dislocation_y_mm: dislocY,
                });
                onClose();
              }}
            >
              Gerar {countX * countY} Peça(s) na Grade
            </button>
          </div>
        )}

        {tab === "circular" && (
          <div style={{ display: "grid", gap: 10 }}>
            <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 10 }}>
              <label style={{ display: "grid", gap: 4, fontSize: 11 }}>
                <span>Total de Cópias</span>
                <input
                  type="number"
                  min={2}
                  max={120}
                  className="prop-input"
                  value={circCount}
                  onChange={(e) => setCircCount(Math.max(2, Number(e.target.value) || 2))}
                />
              </label>
              <label style={{ display: "grid", gap: 4, fontSize: 11 }}>
                <span>Raio da Matriz (mm)</span>
                <input
                  type="number"
                  step="1"
                  className="prop-input"
                  value={circRadius}
                  onChange={(e) => setCircRadius(Number(e.target.value) || 0)}
                />
              </label>
              <label style={{ display: "grid", gap: 4, fontSize: 11 }}>
                <span>Ângulo Total (°)</span>
                <input
                  type="number"
                  step="15"
                  className="prop-input"
                  value={circAngle}
                  onChange={(e) => setCircAngle(Number(e.target.value) || 360)}
                />
              </label>
              <label style={{ display: "flex", alignItems: "center", gap: 8, fontSize: 11, marginTop: 16 }}>
                <input
                  type="checkbox"
                  checked={circRotate}
                  onChange={(e) => setCircRotate(e.target.checked)}
                />
                <span>Rotacionar cópias ao centro</span>
              </label>
            </div>
            <button
              type="button"
              className="btn-primary"
              disabled={selectedCount < 1}
              onClick={() => {
                onApplyCircular({
                  count: circCount,
                  radius_mm: circRadius,
                  total_angle_deg: circAngle,
                  rotate_copies: circRotate,
                });
                onClose();
              }}
            >
              Gerar Matriz Circular ({circCount}×)
            </button>
          </div>
        )}

        {tab === "offset" && (
          <div style={{ display: "grid", gap: 10 }}>
            <div style={{ display: "flex", gap: 8 }}>
              <button
                type="button"
                className={`btn-secondary ${offDirection === "out" ? "active" : ""}`}
                style={{ flex: 1 }}
                onClick={() => setOffDirection("out")}
              >
                Para Fora (+)
              </button>
              <button
                type="button"
                className={`btn-secondary ${offDirection === "in" ? "active" : ""}`}
                style={{ flex: 1 }}
                onClick={() => setOffDirection("in")}
              >
                Para Dentro (-)
              </button>
            </div>
            <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 10 }}>
              <label style={{ display: "grid", gap: 4, fontSize: 11 }}>
                <span>Passo por Cópia (mm)</span>
                <input
                  type="number"
                  step="0.5"
                  min="0.05"
                  className="prop-input"
                  value={offStep}
                  onChange={(e) => setOffStep(Math.max(0.05, Number(e.target.value) || 1))}
                />
              </label>
              <label style={{ display: "grid", gap: 4, fontSize: 11 }}>
                <span>Quantidade de Contornos</span>
                <input
                  type="number"
                  min={1}
                  max={30}
                  className="prop-input"
                  value={offCopies}
                  onChange={(e) => setOffCopies(Math.max(1, Number(e.target.value) || 1))}
                />
              </label>
            </div>
            <label style={{ display: "flex", alignItems: "center", gap: 8, fontSize: 11 }}>
              <input
                type="checkbox"
                checked={offKeepOrig}
                onChange={(e) => setOffKeepOrig(e.target.checked)}
              />
              <span>Manter contorno original</span>
            </label>
            <button
              type="button"
              className="btn-primary"
              disabled={selectedCount < 1}
              onClick={() => {
                onApplyOffsetCopies({
                  step_mm: offDirection === "out" ? Math.abs(offStep) : -Math.abs(offStep),
                  copies: offCopies,
                  keep_original: offKeepOrig,
                });
                onClose();
              }}
            >
              Aplicar {offCopies} Contorno(s) Concêntrico(s)
            </button>
          </div>
        )}
      </div>
    </div>
  );
}
