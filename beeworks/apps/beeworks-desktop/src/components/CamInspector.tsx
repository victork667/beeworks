import type {
  CamPlan,
  CamRunReq,
  CompiledSummaryDto,
  LeadType,
  SortAlgorithm,
} from "../types/beeworks";

interface Props {
  config: CamRunReq;
  plan: CamPlan | null;
  compiled: CompiledSummaryDto | null;
  simPlaying: boolean;
  simProgress: number;
  onChangeConfig: (next: CamRunReq) => void;
  onRunCam: () => void;
  onAutoFix: () => void;
  onCompilePhSoft: () => void;
  onToggleSimPlay: () => void;
  onChangeSimProgress: (pct: number) => void;
}

export function CamInspector({
  config,
  plan,
  compiled,
  simPlaying,
  simProgress,
  onChangeConfig,
  onRunCam,
  onAutoFix,
  onCompilePhSoft,
  onToggleSimPlay,
  onChangeSimProgress,
}: Props) {
  const patch = <K extends keyof CamRunReq>(k: K, v: CamRunReq[K]) => {
    onChangeConfig({ ...config, [k]: v });
  };

  return (
    <>
      <div className="panel-card">
        <div className="panel-title">Planejamento & Otimização CAM</div>

        <label className="toggle-row">
          <span>Furos antes do contorno (In-to-Out)</span>
          <input
            type="checkbox"
            checked={config.inside_first}
            onChange={(e) => patch("inside_first", e.target.checked)}
          />
        </label>

        <label className="toggle-row">
          <span>Otimizar ponto de entrada</span>
          <input
            type="checkbox"
            checked={config.auto_start_point}
            onChange={(e) => patch("auto_start_point", e.target.checked)}
          />
        </label>

        <div className="field-grid">
          <div className="field">
            <label>Algoritmo</label>
            <select
              className="select-box"
              value={config.algorithm}
              onChange={(e) => patch("algorithm", e.target.value as SortAlgorithm)}
            >
              <option value="TwoOpt">2-Opt</option>
              <option value="NearestNeighbor">Vizinho Mais Próximo</option>
              <option value="ByLayer">Por Camada</option>
              <option value="None">Ordem de Criação</option>
            </select>
          </div>

          <div className="field">
            <label>Lead-in / Out</label>
            <select
              className="select-box"
              value={config.lead_kind}
              onChange={(e) => patch("lead_kind", e.target.value as LeadType)}
            >
              <option value="None">Desativado</option>
              <option value="Line">Linha</option>
              <option value="Arc90">Arco 90°</option>
              <option value="ArcPlusLine">Arco + Linha</option>
            </select>
          </div>

          <div className="field">
            <label>Kerf Global</label>
            <div className="input-wrap">
              <input
                type="number"
                step="0.05"
                className="input-box has-unit mono"
                value={config.kerf_mm}
                onChange={(e) => patch("kerf_mm", Number(e.target.value) || 0)}
              />
              <span className="input-unit">mm</span>
            </div>
          </div>

          <div className="field">
            <label>Lead-in</label>
            <div className="input-wrap">
              <input
                type="number"
                step="0.5"
                min="0"
                className="input-box has-unit mono"
                value={config.lead_in_mm}
                onChange={(e) => patch("lead_in_mm", Number(e.target.value) || 0)}
              />
              <span className="input-unit">mm</span>
            </div>
          </div>

          <div className="field">
            <label>Hora Máquina</label>
            <div className="input-wrap">
              <input
                type="number"
                step="5"
                min="0"
                className="input-box has-unit mono"
                value={config.hourly_rate}
                onChange={(e) => patch("hourly_rate", Number(e.target.value) || 0)}
              />
              <span className="input-unit">R$/h</span>
            </div>
          </div>

          <div className="field">
            <label>Chapa Material</label>
            <div className="input-wrap">
              <input
                type="number"
                step="5"
                min="0"
                className="input-box has-unit mono"
                value={config.material_cost_m2}
                onChange={(e) => patch("material_cost_m2", Number(e.target.value) || 0)}
              />
              <span className="input-unit">R$/m²</span>
            </div>
          </div>
        </div>

        <button type="button" className="btn-primary" onClick={onRunCam}>
          Simular Trajetória CAM
        </button>
      </div>

      {plan && (
        <div className="panel-card">
          <div className="panel-title">
            <span>Resultado da Simulação</span>
            <span className="mono" style={{ color: "var(--gold-hover)" }}>
              {plan.stats.estimated_total_time_s.toFixed(2)} s
            </span>
          </div>

          <div className="stat-grid">
            <div className="stat-cell">
              <div className="stat-label">Corte + Lead</div>
              <div className="stat-val">
                {(plan.stats.total_cut_mm + plan.stats.total_lead_mm).toFixed(1)} mm
              </div>
            </div>
            <div className="stat-cell">
              <div className="stat-label">Gravação</div>
              <div className="stat-val">{plan.stats.total_engrave_mm.toFixed(1)} mm</div>
            </div>
            <div className="stat-cell">
              <div className="stat-label">Desloc. Vazio</div>
              <div className="stat-val">
                {plan.stats.total_rapid_mm.toFixed(1)} mm ({plan.stats.rapid_jump_count})
              </div>
            </div>
            <div className="stat-cell">
              <div className="stat-label">Custo Estimado</div>
              <div className="stat-val">R$ {plan.cost.total_cost.toFixed(2)}</div>
            </div>
          </div>

          <div className="field">
            <label>Player da Trajetória ({simProgress.toFixed(0)}%)</label>
            <div style={{ display: "flex", gap: 8, alignItems: "center" }}>
              <button
                type="button"
                className="btn-secondary"
                onClick={onToggleSimPlay}
                style={{ minWidth: 82, justifyContent: "center" }}
              >
                {simPlaying ? "Pausar" : "Reproduzir"}
              </button>
              <input
                type="range"
                min={0}
                max={100}
                step={1}
                value={simProgress}
                onChange={(e) => onChangeSimProgress(Number(e.target.value))}
                style={{ flex: 1, accentColor: "#F5B800" }}
              />
            </div>
          </div>

          {plan.issues.length > 0 && (
            <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
              <div className="panel-title">
                <span>Defeitos Detectados ({plan.issues.length})</span>
                <button type="button" className="btn-secondary btn-compact" onClick={onAutoFix}>
                  Auto-Corrigir
                </button>
              </div>
              {plan.issues.slice(0, 4).map((iss, idx) => (
                <div key={idx} className="issue-item">
                  [{iss.kind}] {iss.message}
                </div>
              ))}
            </div>
          )}

          <button type="button" className="btn-secondary" onClick={onCompilePhSoft}>
            Compilar Job PhSoft34
          </button>

          {compiled && (
            <div className="stat-cell mono" style={{ fontSize: 11 }}>
              <div>
                Perfil: {compiled.profile} · {compiled.raw_bytes_len} B ({compiled.packet_count} pcts
                ≤ {compiled.max_packet_len} B)
              </div>
              <div style={{ color: "var(--gold-hover)", marginTop: 4 }}>
                Header: {compiled.header_preview_hex}
              </div>
            </div>
          )}
        </div>
      )}
    </>
  );
}
