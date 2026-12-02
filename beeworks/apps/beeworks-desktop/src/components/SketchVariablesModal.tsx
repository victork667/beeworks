import { useState } from "react";
import type {
  ParametricSketch,
  SketchConstraint,
  SketchSolveReport,
} from "../types/beeworks";

interface Props {
  sketch: ParametricSketch | null | undefined;
  report: SketchSolveReport | null | undefined;
  onCreateOrOpenSketch: (presetPlate: boolean) => void;
  onCloseSketch: () => void;
  onUpsertVariable: (name: string, valueMm: number, description?: string) => void;
  onDeleteVariable: (name: string) => void;
  onEditDimension: (dimId: number, expr: string, referenceOnly?: boolean) => void;
  onAddConstraint: (c: SketchConstraint) => void;
  onSolve: () => void;
  onClose: () => void;
}

export function SketchVariablesModal({
  sketch,
  report,
  onCreateOrOpenSketch,
  onCloseSketch,
  onUpsertVariable,
  onDeleteVariable,
  onEditDimension,
  onAddConstraint,
  onSolve,
  onClose,
}: Props) {
  const [varName, setVarName] = useState("");
  const [varVal, setVarVal] = useState("3.0");
  const [varDesc, setVarDesc] = useState("");
  const [dimEdits, setDimEdits] = useState<Record<number, string>>({});

  const statusColor =
    report?.status === "fully_constrained"
      ? "#2DD4BF"
      : report?.status === "over_constrained"
        ? "#F59E0B"
        : "#38BDF8";

  const statusLabel =
    report?.status === "fully_constrained"
      ? "Totalmente Definido"
      : report?.status === "over_constrained"
        ? "Conflito / Sobre-definido"
        : "Sub-definido";

  const dims =
    sketch?.constraints.filter(
      (c): c is Extract<SketchConstraint, { target_expr: string }> =>
        c.type === "distance_x_y" || c.type === "radius_or_diameter" || c.type === "angle"
    ) ?? [];

  const circles = sketch?.entities.filter((e) => e.kind === "circle") ?? [];

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal-dialog" style={{ maxWidth: 660 }} onClick={(e) => e.stopPropagation()}>
        <div className="modal-header">
          <span>Esboço Paramétrico & Variáveis Globais (Etapa 3)</span>
          <button type="button" className="btn-secondary" onClick={onClose}>
            Fechar
          </button>
        </div>

        <div style={{ display: "flex", flexWrap: "wrap", gap: 8, marginBottom: 12, alignItems: "center" }}>
          <button type="button" className="btn-primary" onClick={() => onCreateOrOpenSketch(true)}>
            Gerar Placa Paramétrica (Demo)
          </button>
          <button type="button" className="btn-secondary" onClick={() => onCreateOrOpenSketch(false)}>
            {sketch ? "Recalcular Esboço" : "Novo Esboço Vazio"}
          </button>
          {sketch && (
            <>
              <button type="button" className="btn-secondary" onClick={onSolve}>
                Resolver Solver
              </button>
              <button type="button" className="btn-secondary" onClick={onCloseSketch}>
                Desvincular Esboço
              </button>
            </>
          )}
          {report && (
            <span
              className="mono"
              style={{
                marginLeft: "auto",
                fontSize: 11,
                padding: "4px 8px",
                borderRadius: 4,
                border: `1px solid ${statusColor}`,
                color: statusColor,
              }}
            >
              {statusLabel} · DOF: {report.dof} · res: {report.max_residual.toExponential(1)}
            </span>
          )}
        </div>

        <div style={{ marginBottom: 12 }}>
          <div style={{ fontSize: 12, fontWeight: 600, marginBottom: 6, color: "var(--gold-hover)" }}>
            Variáveis Globais (ex: espessura = 3.0mm, kerf_encaixe = 0.15mm)
          </div>
          <div style={{ display: "flex", gap: 6, marginBottom: 8 }}>
            <input
              type="text"
              placeholder="nome (ex: espessura)"
              className="prop-input"
              style={{ flex: 1 }}
              value={varName}
              onChange={(e) => setVarName(e.target.value)}
            />
            <input
              type="number"
              step="0.05"
              className="prop-input narrow"
              style={{ width: 88 }}
              value={varVal}
              onChange={(e) => setVarVal(e.target.value)}
            />
            <input
              type="text"
              placeholder="descrição opcional"
              className="prop-input"
              style={{ flex: 1 }}
              value={varDesc}
              onChange={(e) => setVarDesc(e.target.value)}
            />
            <button
              type="button"
              className="btn-primary"
              onClick={() => {
                const n = Number(varVal);
                if (varName.trim() && Number.isFinite(n)) {
                  onUpsertVariable(varName.trim(), n, varDesc.trim() || undefined);
                  setVarName("");
                  setVarDesc("");
                }
              }}
            >
              + Salvar
            </button>
          </div>

          {sketch && sketch.variables.length > 0 && (
            <div style={{ display: "grid", gap: 4 }}>
              {sketch.variables.map((v) => (
                <div
                  key={v.name}
                  style={{
                    display: "grid",
                    gridTemplateColumns: "130px 100px 1fr auto",
                    gap: 8,
                    alignItems: "center",
                    padding: "4px 8px",
                    borderRadius: 4,
                    background: "var(--bg-graphite)",
                    border: "1px solid var(--border-hair)",
                  }}
                >
                  <span className="mono" style={{ fontSize: 11, color: "var(--gold-hover)" }}>
                    {v.name}
                  </span>
                  <input
                    type="number"
                    step="0.1"
                    className="prop-input narrow"
                    defaultValue={v.value_mm}
                    onBlur={(e) => {
                      const val = Number(e.target.value);
                      if (Number.isFinite(val) && Math.abs(val - v.value_mm) > 1e-6) {
                        onUpsertVariable(v.name, val);
                      }
                    }}
                    onKeyDown={(e) => {
                      if (e.key === "Enter") {
                        const val = Number(e.currentTarget.value);
                        if (Number.isFinite(val)) onUpsertVariable(v.name, val);
                        e.currentTarget.blur();
                      }
                    }}
                  />
                  <span style={{ fontSize: 11, color: "var(--ink-muted)" }}>{v.description ?? ""}</span>
                  <button type="button" className="btn-secondary" onClick={() => onDeleteVariable(v.name)}>
                    Remover
                  </button>
                </div>
              ))}
            </div>
          )}
        </div>

        {sketch && (
          <div>
            <div style={{ fontSize: 12, fontWeight: 600, marginBottom: 6, color: "var(--gold-hover)" }}>
              Cotas Dirigidas & Restrições ({dims.length} cotas · {sketch.constraints.length} restrições)
            </div>
            {dims.length === 0 ? (
              <div style={{ fontSize: 11, color: "var(--ink-muted)" }}>
                Use a ferramenta Cota Inteligente (D) no canvas para adicionar dimensões dirigidas.
              </div>
            ) : (
              <div style={{ display: "grid", gap: 4, maxHeight: 170, overflowY: "auto" }}>
                {dims.map((d) => {
                  const exprVal = dimEdits[d.id] ?? d.target_expr;
                  const numVal = d.type === "angle" ? d.value_deg : d.value_mm;
                  return (
                    <div
                      key={d.id}
                      style={{
                        display: "grid",
                        gridTemplateColumns: "110px 1fr 78px auto auto",
                        gap: 6,
                        alignItems: "center",
                        padding: "4px 8px",
                        borderRadius: 4,
                        background: "var(--bg-graphite)",
                        border: "1px solid var(--border-hair)",
                      }}
                    >
                      <span className="mono" style={{ fontSize: 11 }}>
                        {d.type === "radius_or_diameter"
                          ? `${d.is_diameter ? "Ø" : "R"} C${d.circle_id}`
                          : d.type === "angle"
                            ? `∠ ${d.l1}/${d.l2}`
                            : `Dist ${d.axis.toUpperCase()}`}
                      </span>
                      <input
                        type="text"
                        className="prop-input"
                        value={exprVal}
                        onChange={(e) => setDimEdits((prev) => ({ ...prev, [d.id]: e.target.value }))}
                        onKeyDown={(e) => {
                          if (e.key === "Enter") {
                            onEditDimension(d.id, exprVal, d.reference_only);
                          }
                        }}
                      />
                      <span className="mono" style={{ fontSize: 11, color: statusColor }}>
                        = {numVal.toFixed(2)} {d.type === "angle" ? "°" : "mm"}
                      </span>
                      <button
                        type="button"
                        className="btn-secondary"
                        onClick={() => onEditDimension(d.id, exprVal, d.reference_only)}
                      >
                        Aplicar
                      </button>
                      <button
                        type="button"
                        className="btn-secondary"
                        title="Converter entre Cota Dirigida e Referência"
                        onClick={() => onEditDimension(d.id, exprVal, !d.reference_only)}
                      >
                        {d.reference_only ? "Ref" : "Dir"}
                      </button>
                    </div>
                  );
                })}
              </div>
            )}

            {circles.length >= 2 && (
              <div style={{ display: "flex", gap: 6, marginTop: 8 }}>
                <button
                  type="button"
                  className="btn-secondary"
                  onClick={() => onAddConstraint({ type: "concentric", c1: circles[0].id, c2: circles[1].id })}
                >
                  ◎ Tornar Furos Concêntricos
                </button>
                <button
                  type="button"
                  className="btn-secondary"
                  onClick={() => onAddConstraint({ type: "equal_radius", c1: circles[0].id, c2: circles[1].id })}
                >
                  = Igualar Raios
                </button>
              </div>
            )}
          </div>
        )}
      </div>
    </div>
  );
}
