import { useState } from "react";
import type { ExportedFileDto, ExportFormat } from "../types/beeworks";

interface Props {
  docName: string;
  onExport: (format: ExportFormat, onlyOutputLayers: boolean) => Promise<ExportedFileDto>;
  onClose: () => void;
}

const FORMAT_INFO: Array<{ id: ExportFormat; title: string; desc: string }> = [
  { id: "svg", title: "SVG Vetorial (.svg)", desc: "Curvas cúbicas nativas em milímetros" },
  { id: "dxf", title: "DXF CAD (.dxf)", desc: "AC1009 compatível com AutoCAD / Corel / LaserCAD" },
  { id: "plt", title: "PLT / HPGL (.plt)", desc: "Plotter industrial 40 u/mm com seleção de penas" },
  { id: "pdf", title: "PDF Vetorial (.pdf)", desc: "Traços vetoriais 1:1 para impressão ou corte" },
  { id: "rd", title: "Controladora Ruida/PhSoft (.rd)", desc: "Binário compilado PhSoft34 pronto para gravar" },
];

export function ExportModal({ docName, onExport, onClose }: Props) {
  const [format, setFormat] = useState<ExportFormat>("dxf");
  const [onlyOutput, setOnlyOutput] = useState(false);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);

  const handleDownload = async () => {
    setBusy(true);
    setErr(null);
    try {
      const file = await onExport(format, onlyOutput);
      const bin = atob(file.content_base64);
      const bytes = new Uint8Array(bin.length);
      for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
      const blob = new Blob([bytes], { type: file.mime });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = file.filename;
      a.click();
      URL.revokeObjectURL(url);
      onClose();
    } catch (e) {
      setErr(String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal-dialog" style={{ maxWidth: 500 }} onClick={(e) => e.stopPropagation()}>
        <div className="modal-header">
          <span>Exportar Multi-Formato — {docName}</span>
          <button type="button" className="btn-secondary" onClick={onClose}>
            Fechar
          </button>
        </div>

        <div style={{ display: "grid", gap: 8, marginBottom: 12 }}>
          {FORMAT_INFO.map((f) => (
            <button
              key={f.id}
              type="button"
              onClick={() => setFormat(f.id)}
              style={{
                display: "flex",
                justifyContent: "space-between",
                alignItems: "center",
                padding: "9px 12px",
                borderRadius: 6,
                border: `1px solid ${format === f.id ? "var(--gold-primary)" : "var(--border-hair)"}`,
                background: format === f.id ? "var(--gold-tint)" : "var(--bg-graphite)",
                color: format === f.id ? "var(--gold-hover)" : "var(--ink-primary)",
                cursor: "pointer",
                textAlign: "left",
              }}
            >
              <div>
                <div style={{ fontWeight: 600, fontSize: 12 }}>{f.title}</div>
                <div style={{ fontSize: 11, color: "var(--ink-muted)" }}>{f.desc}</div>
              </div>
              <span className="mono" style={{ fontSize: 11 }}>
                {format === f.id ? "✓" : ""}
              </span>
            </button>
          ))}
        </div>

        <label
          style={{
            display: "flex",
            alignItems: "center",
            gap: 8,
            fontSize: 12,
            color: "var(--ink-secondary)",
            marginBottom: 12,
            cursor: "pointer",
          }}
        >
          <input
            type="checkbox"
            checked={onlyOutput}
            onChange={(e) => setOnlyOutput(e.target.checked)}
            style={{ accentColor: "#F5B800" }}
          />
          Exportar somente camadas com Saída ativa (ignorar camadas desabilitadas e construção)
        </label>

        {err && (
          <div
            style={{
              padding: "6px 10px",
              borderRadius: 4,
              border: "1px solid var(--state-alert)",
              color: "var(--state-alert)",
              fontSize: 11,
              marginBottom: 10,
            }}
          >
            {err}
          </div>
        )}

        <div style={{ display: "flex", justifyContent: "flex-end", gap: 8 }}>
          <button type="button" className="btn-secondary" onClick={onClose}>
            Cancelar
          </button>
          <button type="button" className="btn-primary" disabled={busy} onClick={handleDownload}>
            {busy ? "Gerando..." : `Exportar .${format.toUpperCase()}`}
          </button>
        </div>
      </div>
    </div>
  );
}
