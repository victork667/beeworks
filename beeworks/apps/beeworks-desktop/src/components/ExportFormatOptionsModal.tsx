import { useState } from "react";
import type { ExportedFileDto, ExportFormat, ExportToPathReq } from "../types/beeworks";

interface Props {
  docName: string;
  targetPath: string | null;
  initialFormat: ExportFormat;
  selectedIds: number[];
  isNativeDesktop: boolean;
  onConfirmToPath: (req: ExportToPathReq) => Promise<ExportedFileDto>;
  onConfirmWebBlob: (format: ExportFormat, onlyOutputLayers: boolean) => Promise<ExportedFileDto>;
  onClose: () => void;
}

const FORMAT_META: Array<{ id: ExportFormat; label: string; desc: string }> = [
  { id: "eps", label: "EPS — PostScript Encapsulado (.eps)", desc: "Curvas cúbicas compatíveis com Corel / Illustrator / RIP" },
  { id: "ai", label: "AI — Adobe Illustrator (.ai)", desc: "Vetor compatível com Adobe Illustrator e suítes CAD" },
  { id: "svg", label: "SVG — Vetor Escalável (.svg)", desc: "Curvas cúbicas nativas em milímetros" },
  { id: "dxf", label: "DXF — AutoCAD R12/AC1009 (.dxf)", desc: "Camadas por cor ACI compatíveis com LaserCAD / CNC" },
  { id: "plt", label: "PLT — HPGL Plotter (.plt)", desc: "Coordenadas 40 u/mm com seleção SP por camada" },
  { id: "pdf", label: "PDF — Documento Vetorial (.pdf)", desc: "Traços vetoriais 1:1 prontos para conferência" },
  { id: "png", label: "PNG — Imagem Raster (.png)", desc: "Imagem de alta definição com opção de fundo transparente" },
  { id: "jpg", label: "JPG — Imagem JPEG (.jpg)", desc: "Prévia comprimida para cliente / orçamento" },
  { id: "bmp", label: "BMP — Bitmap (.bmp)", desc: "Imagem raster sem perda" },
  { id: "webp", label: "WEBP — Imagem Moderna (.webp)", desc: "Compressão moderna sem perda com transparência" },
  { id: "rd", label: "RD — Controladora Ruida/PhSoft (.rd)", desc: "Binário compilado PhSoft34 pronto para cortar" },
];

export function ExportFormatOptionsModal(props: Props) {
  const [tab, setTab] = useState<"geral" | "avancadas">("geral");
  const [format, setFormat] = useState<ExportFormat>(props.initialFormat);
  const [psLevel, setPsLevel] = useState<"level2" | "level3">("level2");
  const [colorSpace, setColorSpace] = useState<"rgb" | "cmyk" | "grayscale">("rgb");
  const [textAsCurves, setTextAsCurves] = useState(true);
  const [boundsMode, setBoundsMode] = useState<"objects" | "page">("objects");
  const [onlySelected, setOnlySelected] = useState(false);
  const [onlyOutputLayers, setOnlyOutputLayers] = useState(props.initialFormat === "rd");
  const [dpi, setDpi] = useState(300);
  const [transparentBg, setTransparentBg] = useState(true);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);

  const isEps = format === "eps";
  const isRaster = format === "png" || format === "jpg" || format === "bmp" || format === "webp";
  const isRd = format === "rd";
  const extUpper = format.toUpperCase();

  const handleSubmit = async () => {
    setBusy(true);
    setErr(null);
    try {
      if (props.targetPath && props.isNativeDesktop) {
        await props.onConfirmToPath({
          path: props.targetPath,
          format,
          only_output_layers: onlyOutputLayers,
          only_selected: onlySelected,
          selected_ids: props.selectedIds,
          bounds_mode: boundsMode,
          eps_ps_level: psLevel,
          eps_color_space: colorSpace,
          text_as_curves: textAsCurves,
          dpi,
          transparent_bg: transparentBg,
        });
        props.onClose();
        return;
      }

      const file = await props.onConfirmWebBlob(format, onlyOutputLayers);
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
      props.onClose();
    } catch (e) {
      setErr(String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="modal-backdrop" onClick={props.onClose}>
      <div className="modal-dialog" style={{ maxWidth: 520 }} onClick={(e) => e.stopPropagation()}>
        <div className="modal-header">
          <span>Exportar {extUpper} — {props.docName}</span>
          <button type="button" className="btn-secondary" onClick={props.onClose}>
            Cancelar
          </button>
        </div>

        {props.targetPath && (
          <div
            className="mono"
            style={{
              fontSize: 10,
              color: "var(--accent-teal)",
              marginBottom: 10,
              padding: "6px 8px",
              background: "var(--bg-obsidian)",
              borderRadius: 4,
              border: "1px solid var(--border-subtle)",
              wordBreak: "break-all",
            }}
          >
            Destino: {props.targetPath}
          </div>
        )}

        {/* Abas Geral / Avançadas estilo CorelDRAW */}
        <div style={{ display: "flex", gap: 6, marginBottom: 12, borderBottom: "1px solid var(--border-subtle)", paddingBottom: 8 }}>
          <button
            type="button"
            className={tab === "geral" ? "btn-gold" : "btn-secondary"}
            style={{ padding: "5px 14px", fontSize: 12 }}
            onClick={() => setTab("geral")}
          >
            Geral
          </button>
          <button
            type="button"
            className={tab === "avancadas" ? "btn-gold" : "btn-secondary"}
            style={{ padding: "5px 14px", fontSize: 12 }}
            onClick={() => setTab("avancadas")}
          >
            Avançadas
          </button>
        </div>

        {tab === "geral" && (
          <div style={{ display: "grid", gap: 12 }}>
            {!props.targetPath && (
              <label style={{ display: "grid", gap: 4, fontSize: 12, color: "var(--text-secondary)" }}>
                <span>Formato de Exportação:</span>
                <select value={format} onChange={(e) => setFormat(e.target.value as ExportFormat)}>
                  {FORMAT_META.map((m) => (
                    <option key={m.id} value={m.id}>
                      {m.label}
                    </option>
                  ))}
                </select>
              </label>
            )}

            {isEps && (
              <>
                <div className="export-group-box">
                  <div className="export-group-title">Compatibilidade PostScript</div>
                  <div className="export-row">
                    <span>Nível PostScript:</span>
                    <select value={psLevel} onChange={(e) => setPsLevel(e.target.value as "level2" | "level3")}>
                      <option value="level2">PostScript Nível 2 (Corel / Padrão)</option>
                      <option value="level3">PostScript Nível 3</option>
                    </select>
                  </div>
                  <div className="export-row">
                    <span>Exportar texto como:</span>
                    <div style={{ display: "flex", gap: 12 }}>
                      <label><input type="radio" checked={textAsCurves} onChange={() => setTextAsCurves(true)} /> Curvas</label>
                      <label><input type="radio" checked={!textAsCurves} onChange={() => setTextAsCurves(false)} /> Texto</label>
                    </div>
                  </div>
                </div>

                <div className="export-group-box">
                  <div className="export-group-title">Gerenciamento de Cores</div>
                  <div className="export-row">
                    <span>Saída de cores como:</span>
                    <select value={colorSpace} onChange={(e) => setColorSpace(e.target.value as "rgb" | "cmyk" | "grayscale")}>
                      <option value="rgb">RGB</option>
                      <option value="cmyk">CMYK</option>
                      <option value="grayscale">Escala de cinza</option>
                    </select>
                  </div>
                </div>
              </>
            )}

            {isRaster && (
              <div className="export-group-box">
                <div className="export-group-title">Resolução da Imagem ({extUpper})</div>
                <div className="export-row">
                  <span>Resolução (DPI):</span>
                  <select value={dpi} onChange={(e) => setDpi(Number(e.target.value))}>
                    <option value={96}>96 DPI (Tela)</option>
                    <option value={150}>150 DPI (Padrão)</option>
                    <option value={300}>300 DPI (Alta Definição)</option>
                    <option value={600}>600 DPI (Gráfica / Precisão)</option>
                  </select>
                </div>
                {(format === "png" || format === "webp") && (
                  <label className="export-check">
                    <input
                      type="checkbox"
                      checked={transparentBg}
                      onChange={(e) => setTransparentBg(e.target.checked)}
                    />
                    <span>Fundo transparente</span>
                  </label>
                )}
              </div>
            )}

            {isRd && (
              <div className="export-group-box">
                <div className="export-group-title">Controladora Ruida / PhSoft34 (.rd)</div>
                <p style={{ margin: 0, fontSize: 11, color: "var(--text-secondary)" }}>
                  Compila o plano CAM completo usando a Origem de Corte atual (Topo-Esquerdo do Objeto ou configurado no Dock CAM) e ordem In-to-Out.
                </p>
              </div>
            )}

            {!isEps && !isRaster && !isRd && (
              <div className="export-group-box">
                <div className="export-group-title">Opções do Formato ({extUpper})</div>
                <p style={{ margin: 0, fontSize: 11, color: "var(--text-secondary)" }}>
                  {FORMAT_META.find((m) => m.id === format)?.desc ?? "Exportação vetorial em escala 1:1 mm."}
                </p>
              </div>
            )}

            <div className="export-group-box">
              <div className="export-group-title">Limites & Seleção</div>
              <div style={{ display: "flex", gap: 14, flexWrap: "wrap", fontSize: 12 }}>
                <label>
                  <input type="radio" checked={boundsMode === "objects"} onChange={() => setBoundsMode("objects")} />{" "}
                  Limites pelos Objetos
                </label>
                <label>
                  <input type="radio" checked={boundsMode === "page"} onChange={() => setBoundsMode("page")} />{" "}
                  Limites da Mesa ({extUpper === "EPS" ? "Página" : "Bed 1:1"})
                </label>
              </div>
              {props.selectedIds.length > 0 && (
                <label className="export-check">
                  <input
                    type="checkbox"
                    checked={onlySelected}
                    onChange={(e) => setOnlySelected(e.target.checked)}
                  />
                  <span>Exportar somente selecionados ({props.selectedIds.length})</span>
                </label>
              )}
              <label className="export-check">
                <input
                  type="checkbox"
                  checked={onlyOutputLayers}
                  onChange={(e) => setOnlyOutputLayers(e.target.checked)}
                />
                <span>Exportar somente camadas com Saída (Output = ON)</span>
              </label>
            </div>
          </div>
        )}

        {tab === "avancadas" && (
          <div style={{ display: "grid", gap: 10 }}>
            <div className="export-group-box">
              <div className="export-group-title">Otimização de Curvas e Precisão</div>
              <p style={{ margin: 0, fontSize: 11, color: "var(--text-secondary)", lineHeight: 1.5 }}>
                • Curvas cúbicas de Bézier são preservadas nativamente em SVG, EPS, AI e PDF.<br />
                • Camadas de construção (Construction Lines) e objetos ocultos são automaticamente excluídos.<br />
                • DXF e PLT utilizam tolerância sub-milimétrica (0.01–0.02 mm) e escala 1:1 em milímetros.
              </p>
            </div>
            <div className="export-group-box">
              <div className="export-group-title">Resumo de Saída</div>
              <div className="mono" style={{ fontSize: 11, color: "var(--accent-teal)" }}>
                Formato: {extUpper} · Escopo: {onlySelected && props.selectedIds.length > 0 ? "Seleção" : "Documento"} · Limites: {boundsMode === "page" ? "Mesa/Página" : "Objetos"}
              </div>
            </div>
          </div>
        )}

        {err && <div style={{ color: "var(--gold-bright)", fontSize: 11, marginTop: 10 }}>{err}</div>}

        <div style={{ display: "flex", justifyContent: "flex-end", gap: 8, marginTop: 14 }}>
          <button type="button" className="btn-secondary" onClick={props.onClose}>
            Cancelar
          </button>
          <button type="button" className="btn-gold" disabled={busy} onClick={() => void handleSubmit()}>
            {busy ? "Exportando..." : `OK — Exportar ${extUpper}`}
          </button>
        </div>
      </div>
    </div>
  );
}
