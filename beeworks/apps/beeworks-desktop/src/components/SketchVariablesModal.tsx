import { useState } from "react";
import type { CanvasDimension, SketchVariable } from "../types/beeworks";

interface Props {
  variables: SketchVariable[];
  dimensions: CanvasDimension[];
  onUpsertVariable: (name: string, valueMm: number, description?: string) => void;
  onDeleteVariable: (name: string) => void;
  onUpdateDimension: (dim: CanvasDimension, expr: string, referenceOnly: boolean) => void;
  onDeleteDimension: (id: number) => void;
  onClose: () => void;
}

const DIM_KIND_LABELS: Record<CanvasDimension["kind"], string> = {
  object_width: "Largura (L)",
  object_height: "Altura (A)",
  diameter: "Diâmetro (Ø)",
  radius: "Raio (R)",
  edge_length: "Aresta",
  distance_x: "Dist. X",
  distance_y: "Dist. Y",
  distance_aligned: "Distância",
};

export function SketchVariablesModal({
  variables,
  dimensions,
  onUpsertVariable,
  onDeleteVariable,
  onUpdateDimension,
  onDeleteDimension,
  onClose,
}: Props) {
  const [varName, setVarName] = useState("");
  const [varVal, setVarVal] = useState("3.0");
  const [varDesc, setVarDesc] = useState("");
  const [dimEdits, setDimEdits] = useState<Record<number, string>>({});

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal-dialog" style={{ maxWidth: 660 }} onClick={(e) => e.stopPropagation()}>
        <div className="modal-header">
          <span>Parâmetros &amp; Variáveis Globais (fx)</span>
          <button type="button" className="btn-secondary" onClick={onClose}>
            Fechar
          </button>
        </div>

        <div style={{ fontSize: 11, color: "var(--ink-secondary)", marginBottom: 12 }}>
          Defina variáveis reutilizáveis (ex.: <span className="mono" style={{ color: "var(--gold-hover)" }}>espessura</span>,{" "}
          <span className="mono" style={{ color: "var(--gold-hover)" }}>kerf</span>) e use-as nas cotas diretas da ferramenta{" "}
          <span className="mono" style={{ color: "#38BDF8" }}>D</span> (ex.: <span className="mono">espessura * 2</span>).
        </div>

        <div style={{ marginBottom: 14 }}>
          <div style={{ fontSize: 12, fontWeight: 600, marginBottom: 6, color: "var(--gold-hover)" }}>
            Variáveis Globais
          </div>
          <div style={{ display: "flex", gap: 6, marginBottom: 8 }}>
            <input
              type="text"
              placeholder="nome (ex: encaixe)"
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

          {variables.length === 0 ? (
            <div style={{ fontSize: 11, color: "var(--ink-muted)" }}>Nenhuma variável global cadastrada.</div>
          ) : (
            <div style={{ display: "grid", gap: 4 }}>
              {variables.map((v) => (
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

        <div>
          <div style={{ fontSize: 12, fontWeight: 600, marginBottom: 6, color: "#38BDF8" }}>
            Cotas Ativas no Desenho ({dimensions.length})
          </div>
          {dimensions.length === 0 ? (
            <div style={{ fontSize: 11, color: "var(--ink-muted)" }}>
              Selecione a ferramenta Cota Inteligente (D), clique em qualquer objeto ou entre dois objetos e puxe para posicionar a medida.
            </div>
          ) : (
            <div style={{ display: "grid", gap: 4, maxHeight: 200, overflowY: "auto" }}>
              {dimensions.map((d) => {
                const exprVal = dimEdits[d.id] ?? d.target_expr;
                return (
                  <div
                    key={d.id}
                    style={{
                      display: "grid",
                      gridTemplateColumns: "110px 1fr 84px auto auto auto",
                      gap: 6,
                      alignItems: "center",
                      padding: "4px 8px",
                      borderRadius: 4,
                      background: "var(--bg-graphite)",
                      border: "1px solid var(--border-hair)",
                    }}
                  >
                    <span className="mono" style={{ fontSize: 11 }}>
                      #{d.id} {DIM_KIND_LABELS[d.kind]}
                    </span>
                    <input
                      type="text"
                      className="prop-input"
                      value={exprVal}
                      onChange={(e) => setDimEdits((prev) => ({ ...prev, [d.id]: e.target.value }))}
                      onKeyDown={(e) => {
                        if (e.key === "Enter") {
                          onUpdateDimension(d, exprVal, d.reference_only);
                        }
                      }}
                    />
                    <span className="mono" style={{ fontSize: 11, color: d.reference_only ? "var(--ink-muted)" : "#2DD4BF" }}>
                      = {d.value_mm.toFixed(2)} mm
                    </span>
                    <button
                      type="button"
                      className="btn-secondary"
                      onClick={() => onUpdateDimension(d, exprVal, d.reference_only)}
                    >
                      Aplicar
                    </button>
                    <button
                      type="button"
                      className="btn-secondary"
                      title="Alternar entre Cota Dirigida e Apenas Referência"
                      onClick={() => onUpdateDimension(d, exprVal, !d.reference_only)}
                    >
                      {d.reference_only ? "Ref" : "Dir"}
                    </button>
                    <button
                      type="button"
                      className="btn-secondary"
                      title="Remover cota"
                      onClick={() => onDeleteDimension(d.id)}
                    >
                      ×
                    </button>
                  </div>
                );
              })}
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
