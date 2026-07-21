import { invoke } from "@tauri-apps/api/core";

type Voice = {
  id: number;
  voice_id: string;
  name: string;
  category?: string | null;
  labels?: Record<string, string> | null;
};

type GenerationSummary = {
  id: number;
  text: string;
  voice_id: string;
  model_id: string;
  output_format: string;
  language_code?: string | null;
  quality_preset?: string | null;
  stability?: number | null;
  similarity_boost?: number | null;
  style?: number | null;
  speaker_boost?: boolean | null;
  character_count: number;
  content_type: string;
  has_audio: boolean;
  request_id?: string | null;
  remote_history_item_id?: string | null;
  inserted_at: string;
};

type AppStatus = {
  api_key_configured: boolean;
  has_login: boolean;
};

type GenerationCreated = {
  id: number;
  text: string;
  voice_id: string;
  character_count: number;
  has_audio: boolean;
};

type GenerationAudio = {
  id: number;
  content_type: string;
  audio_base64: string;
};

type View = "studio" | "clone" | "recentes" | "config";

const MAX_CHARS = 5000;

const QUALITY_LABELS: Record<string, string> = {
  high: "Alta fidelidade",
  balanced: "Equilibrado",
  consistent: "Mais consistente",
};

const LANGUAGE_LABELS: Record<string, string> = {
  pt: "Português",
  en: "Inglês",
  es: "Espanhol",
  fr: "Francês",
  it: "Italiano",
  de: "Alemão",
  ja: "Japonês",
};

const MODEL_LABELS: Record<string, string> = {
  eleven_multilingual_v2: "Eleven Multilingual v2",
  eleven_turbo_v2_5: "Eleven Turbo v2.5",
  eleven_flash_v2_5: "Eleven Flash v2.5",
};

const QUALITY_HINTS: Record<string, string> = {
  high: "Alta fidelidade: mais expressão e proximidade da voz original.",
  balanced: "Equilibrado: boa estabilidade com naturalidade moderada.",
  consistent: "Mais consistente: fala estável e previsível, menos variação.",
};

let voices: Voice[] = [];
let generations: GenerationSummary[] = [];
let apiKeyConfigured = false;
let advancedOpen = false;
let recentGenerationId: number | null = null;
let voiceSearch = "";

const $ = <T extends HTMLElement>(sel: string) =>
  document.querySelector(sel) as T | null;

function navLinkClass(active: boolean): string {
  return active
    ? "nav-link rounded-full border border-[#7fd6e8]/45 bg-[#0f1b31] px-4 py-2 text-[#7fd6e8] transition"
    : "nav-link rounded-full border border-white/10 px-4 py-2 text-white/60 transition hover:border-[#7fd6e8]/35 hover:text-[#7fd6e8]";
}

function setView(view: View) {
  for (const v of ["studio", "clone", "recentes", "config"] as View[]) {
    const el = $(`#view-${v}`);
    if (!el) continue;
    if (v === view) {
      el.classList.remove("hidden");
      if (v === "recentes") el.classList.add("grid");
    } else {
      el.classList.add("hidden");
      el.classList.remove("grid");
    }
  }
  document.querySelectorAll<HTMLButtonElement>(".nav-link").forEach((btn) => {
    const isActive = btn.dataset.view === view;
    btn.className = navLinkClass(isActive);
  });
  if (view === "recentes") {
    void loadHistory();
    renderVoicesList();
  }
}

function excerpt(text: string, max = 120): string {
  const t = text.trim();
  if (t.length <= max) return t;
  return `${t.slice(0, max - 1)}…`;
}

function characterCount(text: string): number {
  return [...text].length;
}

function usageLabel(text: string): string {
  const n = characterCount(text);
  if (n === 0) return "vazio";
  if (n < 10) return "muito curto";
  if (n <= 500) return "leve";
  if (n <= 2000) return "médio";
  if (n <= MAX_CHARS) return "pesado";
  return "acima do limite";
}

function usageHint(text: string): string {
  const n = characterCount(text);
  if (n === 0) return "Digite o texto da geração";
  if (n < 10) return "Mínimo de 10 caracteres";
  if (n > MAX_CHARS) return "Reduza o texto para operar com mais estabilidade";
  return "Dentro do limite prático";
}

function usageColorClass(text: string): string {
  const n = characterCount(text);
  if (n === 0) return "text-white/45";
  if (n < 10 || n > MAX_CHARS) return "text-[#f7b38b]";
  if (n > 2000) return "text-[#ffd9c9]";
  return "text-[#7fd6e8]";
}

function qualityLabel(preset: string | null | undefined): string {
  if (!preset) return "Preset padrão";
  return QUALITY_LABELS[preset] ?? preset;
}

function languageLabel(code: string | null | undefined): string {
  if (!code) return "Idioma automático";
  return LANGUAGE_LABELS[code] ?? code;
}

function modelLabel(id: string | null | undefined): string {
  if (!id) return "Modelo";
  return MODEL_LABELS[id] ?? id;
}

function voiceName(voiceId: string): string {
  const v = voices.find((x) => x.voice_id === voiceId);
  return v?.name ?? voiceId;
}

function formValues() {
  return {
    text: ($("#text") as HTMLTextAreaElement)?.value ?? "",
    voice_id: ($("#voice_id") as HTMLSelectElement)?.value ?? "",
    model_id: ($("#model_id") as HTMLSelectElement)?.value ?? "eleven_multilingual_v2",
    language_code: ($("#language_code") as HTMLSelectElement)?.value ?? "pt",
    quality_preset: ($("#quality_preset") as HTMLSelectElement)?.value ?? "high",
    output_format: ($("#output_format") as HTMLSelectElement)?.value ?? "mp3_44100_128",
    stability: parseFloat(($("#stability") as HTMLInputElement)?.value || "0.35"),
    similarity_boost: parseFloat(
      ($("#similarity_boost") as HTMLInputElement)?.value || "0.9",
    ),
    style: parseFloat(($("#style") as HTMLInputElement)?.value || "0.15"),
    speaker_boost: ($("#speaker_boost") as HTMLSelectElement)?.value === "true",
  };
}

function updateMeters() {
  const { text, voice_id, model_id, language_code, quality_preset, output_format } =
    formValues();
  const n = characterCount(text);
  const chars = `${n} / ${MAX_CHARS}`;
  const credits = `${n} credits`;

  const charPill = $("#char-pill");
  const creditPill = $("#credit-pill");
  const usagePill = $("#usage-pill");
  const charCounter = $("#char-counter");
  const creditEstimate = $("#credit-estimate");
  const usageHintEl = $("#usage-hint");
  const configSummary = $("#config-summary");
  const voiceIdDisplay = $("#voice-id-display");
  const qualityHint = $("#quality-hint");

  if (charPill) charPill.textContent = `${chars} chars`;
  if (creditPill) creditPill.textContent = credits;
  if (usagePill) usagePill.textContent = usageLabel(text);
  if (charCounter) charCounter.textContent = chars;
  if (creditEstimate) creditEstimate.textContent = credits;
  if (usageHintEl) {
    usageHintEl.textContent = usageHint(text);
    usageHintEl.className = `font-semibold ${usageColorClass(text)}`;
  }
  if (configSummary) {
    configSummary.textContent = [
      voiceName(voice_id) || "Voz",
      modelLabel(model_id),
      qualityLabel(quality_preset),
      languageLabel(language_code),
      output_format,
    ].join(" • ");
  }
  if (voiceIdDisplay) voiceIdDisplay.textContent = voice_id || "—";
  if (qualityHint) {
    qualityHint.textContent =
      QUALITY_HINTS[quality_preset] ?? QUALITY_HINTS.high;
  }
}

function showFeedback(kind: "info" | "error", message: string) {
  const el = $("#form-feedback");
  if (!el) return;
  el.classList.remove("hidden");
  el.textContent = message;
  if (kind === "info") {
    el.className =
      "mt-6 rounded-[1.5rem] border border-[#7fd6e8]/25 bg-[#7fd6e8]/10 p-4 text-sm leading-6 text-[#d9f7fd]";
  } else {
    el.className =
      "mt-6 rounded-[1.5rem] border border-[#f29c6b]/30 bg-[#f29c6b]/10 p-4 text-sm leading-6 text-[#ffe0cf]";
  }
}

function clearFeedback() {
  const el = $("#form-feedback");
  if (!el) return;
  el.classList.add("hidden");
  el.textContent = "";
}

function fillVoiceSelect(selected?: string) {
  const select = $("#voice_id") as HTMLSelectElement | null;
  if (!select) return;
  select.innerHTML = "";
  const empty = $("#empty-voices");
  if (voices.length === 0) {
    const opt = document.createElement("option");
    opt.value = "";
    opt.textContent = "Nenhuma voz em cache";
    select.appendChild(opt);
    empty?.classList.remove("hidden");
    return;
  }
  empty?.classList.add("hidden");
  for (const voice of voices) {
    const opt = document.createElement("option");
    opt.value = voice.voice_id;
    opt.textContent = voice.category
      ? `${voice.name} (${voice.category})`
      : voice.name;
    if (selected && selected === voice.voice_id) opt.selected = true;
    select.appendChild(opt);
  }
  if (!selected && voices[0]) select.value = voices[0].voice_id;
  updateMeters();
}

function renderVoicesList() {
  const list = $("#voices-list");
  const count = $("#voices-count");
  if (count) count.textContent = `${voices.length} vozes`;
  if (!list) return;
  list.innerHTML = "";

  if (voices.length === 0) {
    list.innerHTML = `<div class="rounded-[1.4rem] border border-[#f29c6b]/25 bg-[#f29c6b]/10 p-4 text-sm text-[#ffe0cf]">
      Configure ELEVENLABS_API_KEY e sincronize para carregar as vozes.
    </div>`;
    return;
  }

  const q = voiceSearch.trim().toLowerCase();
  const selected = ($("#voice_id") as HTMLSelectElement)?.value;
  const filtered = voices.filter((v) => {
    if (!q) return true;
    const accent = (v.labels as Record<string, string> | null)?.accent ?? "";
    return (
      v.name.toLowerCase().includes(q) ||
      v.voice_id.toLowerCase().includes(q) ||
      accent.toLowerCase().includes(q) ||
      (v.category ?? "").toLowerCase().includes(q)
    );
  });

  if (filtered.length === 0) {
    list.innerHTML = `<div class="rounded-[1.4rem] border border-dashed border-white/10 p-4 text-sm text-white/45">
      Nenhuma voz encontrada para esse filtro.
    </div>`;
    return;
  }

  for (const voice of filtered) {
    const isSelected = voice.voice_id === selected;
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = isSelected
      ? "block w-full rounded-[1.4rem] border border-[#7fd6e8]/50 bg-[#0f1b31] p-4 text-left shadow-[0_0_0_1px_rgba(127,214,232,0.15)] transition"
      : "block w-full rounded-[1.4rem] border border-white/10 bg-white/[0.03] p-4 text-left transition hover:border-[#7fd6e8]/35 hover:bg-[#0f1b31]";
    const accent =
      (voice.labels as Record<string, string> | null)?.accent || "Sem accent";
    btn.innerHTML = `
      <div class="flex items-start justify-between gap-4">
        <div>
          <p class="text-lg font-semibold text-[#f7f1e8]">${escapeHtml(voice.name)}</p>
          <p class="mt-1 text-xs uppercase tracking-[0.18em] text-white/35">${escapeHtml(voice.voice_id)}</p>
        </div>
        <span class="rounded-full border border-white/10 px-3 py-1 text-[11px] uppercase tracking-[0.16em] text-[#ffd4bd]">
          ${escapeHtml(voice.category || "voice")}
        </span>
      </div>
      <div class="mt-4 flex items-center justify-between gap-3 text-sm text-white/55">
        <span>${escapeHtml(accent)}</span>
        <span class="${isSelected ? "text-[#7fd6e8]" : "text-white/40"}">
          ${isSelected ? "selecionada" : "clique para usar"}
        </span>
      </div>`;
    btn.addEventListener("click", () => {
      const select = $("#voice_id") as HTMLSelectElement | null;
      if (select) select.value = voice.voice_id;
      updateMeters();
      renderVoicesList();
      setView("studio");
      showFeedback("info", `Voz "${voice.name}" selecionada no Studio.`);
    });
    list.appendChild(btn);
  }
}

function escapeHtml(s: string): string {
  return s
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

function localDatetime(iso: string): string {
  try {
    return new Date(iso).toLocaleString("pt-BR");
  } catch {
    return iso;
  }
}

function renderHistory() {
  const list = $("#history-list");
  const count = $("#history-count");
  if (count) count.textContent = `${generations.length} locais`;
  if (!list) return;
  list.innerHTML = "";

  if (generations.length === 0) {
    list.innerHTML = `<div class="col-span-full rounded-[1.5rem] border border-dashed border-white/10 p-10 text-center text-white/45">
      Nenhum áudio gerado ainda
    </div>`;
    return;
  }

  for (const generation of generations) {
    const article = document.createElement("article");
    const isRecent = generation.id === recentGenerationId;
    article.className = isRecent
      ? "rounded-[1.5rem] border border-[#7fd6e8]/45 bg-white/[0.03] p-5 shadow-[0_0_0_1px_rgba(127,214,232,0.12)]"
      : "rounded-[1.5rem] border border-white/10 bg-white/[0.03] p-5";

    article.innerHTML = `
      <div class="flex items-start justify-between gap-3">
        <div>
          <p class="text-[11px] uppercase tracking-[0.24em] text-[#7fd6e8]/70">
            ${escapeHtml(voiceName(generation.voice_id))}
          </p>
          <h3 class="mt-3 text-lg font-semibold leading-6 text-[#f7f1e8]">
            ${escapeHtml(excerpt(generation.text))}
          </h3>
        </div>
        <span class="rounded-full border border-white/10 px-3 py-1 text-[11px] text-white/55">
          ${generation.character_count} chars
        </span>
      </div>
      <div class="mt-4 space-y-1 text-sm text-white/58">
        <p>${escapeHtml(modelLabel(generation.model_id))}</p>
        <p>${escapeHtml(qualityLabel(generation.quality_preset))}</p>
        <p>${escapeHtml(languageLabel(generation.language_code))}</p>
        <p>${escapeHtml(generation.output_format)}</p>
        <p class="text-xs text-white/30">${escapeHtml(localDatetime(generation.inserted_at))}</p>
      </div>
      <div class="player-slot mt-4"></div>
      <div class="mt-4 flex flex-wrap items-center gap-4">
        <button type="button" data-action="reuse" class="text-sm font-semibold text-[#7fd6e8] underline decoration-[#7fd6e8]/35 underline-offset-4">
          usar novamente esta configuração
        </button>
        <button type="button" data-action="play" class="text-sm font-semibold text-[#7fd6e8] underline decoration-[#7fd6e8]/35 underline-offset-4" ${generation.has_audio ? "" : "disabled"}>
          ouvir agora
        </button>
        <button type="button" data-action="download" class="text-sm font-semibold text-[#7fd6e8] underline decoration-[#7fd6e8]/35 underline-offset-4" ${generation.has_audio ? "" : "disabled"}>
          baixar mp3
        </button>
      </div>
      <details class="mt-4 rounded-[1.2rem] border border-white/10 bg-[#0d1729] px-4 py-3 text-sm text-white/58">
        <summary class="cursor-pointer list-none font-medium text-[#f7f1e8]">Detalhes técnicos</summary>
        <div class="mt-3 space-y-2 text-xs uppercase tracking-[0.14em] text-white/38">
          <p>Voice ID: ${escapeHtml(generation.voice_id)}</p>
          <p>Request ID: ${escapeHtml(generation.request_id || "sem request id")}</p>
          <p>History item: ${escapeHtml(generation.remote_history_item_id || "sem history item")}</p>
        </div>
      </details>
    `;

    article
      .querySelector('[data-action="reuse"]')
      ?.addEventListener("click", () => reuseGeneration(generation));
    article
      .querySelector('[data-action="play"]')
      ?.addEventListener("click", () =>
        void playGeneration(generation, article.querySelector(".player-slot")),
      );
    article
      .querySelector('[data-action="download"]')
      ?.addEventListener("click", () => void downloadGeneration(generation));

    list.appendChild(article);
  }
}

function reuseGeneration(g: GenerationSummary) {
  const text = $("#text") as HTMLTextAreaElement | null;
  const voice = $("#voice_id") as HTMLSelectElement | null;
  const model = $("#model_id") as HTMLSelectElement | null;
  const lang = $("#language_code") as HTMLSelectElement | null;
  const quality = $("#quality_preset") as HTMLSelectElement | null;
  const format = $("#output_format") as HTMLSelectElement | null;
  const stability = $("#stability") as HTMLInputElement | null;
  const sim = $("#similarity_boost") as HTMLInputElement | null;
  const style = $("#style") as HTMLInputElement | null;
  const boost = $("#speaker_boost") as HTMLSelectElement | null;

  if (text) text.value = g.text;
  if (voice) voice.value = g.voice_id;
  if (model) model.value = g.model_id;
  if (lang && g.language_code) lang.value = g.language_code;
  if (quality && g.quality_preset) quality.value = g.quality_preset;
  if (format) format.value = g.output_format;
  if (stability && g.stability != null) stability.value = String(g.stability);
  if (sim && g.similarity_boost != null) sim.value = String(g.similarity_boost);
  if (style && g.style != null) style.value = String(g.style);
  if (boost && g.speaker_boost != null)
    boost.value = g.speaker_boost ? "true" : "false";

  updateMeters();
  setView("studio");
  showFeedback("info", "Configuração reaplicada no Studio.");
}

async function playGeneration(
  g: GenerationSummary,
  slot: Element | null,
): Promise<void> {
  try {
    const audio = await invoke<GenerationAudio>("get_generation_audio", {
      id: g.id,
    });
    if (!slot) return;
    slot.innerHTML = "";
    const player = document.createElement("audio");
    player.controls = true;
    player.className = "w-full opacity-90";
    player.src = `data:${audio.content_type};base64,${audio.audio_base64}`;
    slot.appendChild(player);
    await player.play().catch(() => undefined);
  } catch (e) {
    showFeedback("error", String(e));
  }
}

async function downloadGeneration(g: GenerationSummary): Promise<void> {
  try {
    const audio = await invoke<GenerationAudio>("get_generation_audio", {
      id: g.id,
    });
    const a = document.createElement("a");
    a.href = `data:${audio.content_type};base64,${audio.audio_base64}`;
    a.download = `generation-${g.id}.mp3`;
    a.click();
  } catch (e) {
    showFeedback("error", String(e));
  }
}

async function refreshStatus() {
  try {
    const status = await invoke<AppStatus>("app_status");
    apiKeyConfigured = status.api_key_configured;
    const banner = $("#api-key-banner");
    if (banner) {
      if (apiKeyConfigured) banner.classList.add("hidden");
      else banner.classList.remove("hidden");
    }
    const pill = $("#config-status-pill");
    const body = $("#config-body");
    if (pill) {
      pill.textContent = apiKeyConfigured ? "API key ok" : "sem API key";
    }
    if (body) {
      body.innerHTML = apiKeyConfigured
        ? `<p class="text-[#f7f1e8]">ELEVENLABS_API_KEY detectada no ambiente.</p>
           <p class="mt-2 text-white/55">Não há login/senha neste app desktop — a chave da ElevenLabs é a única configuração de integração.</p>
           <p class="mt-4 text-white/45">has_login: false</p>`
        : `<p class="text-[#ffe0cf]">Defina ELEVENLABS_API_KEY no ambiente e reinicie o app para gerar áudio real e sincronizar vozes remotas.</p>
           <p class="mt-2 text-white/55">Sem login local. O histórico e as vozes em cache ficam no SQLite deste computador.</p>`;
      body.className = apiKeyConfigured
        ? "mt-6 rounded-[1.4rem] border border-white/10 bg-white/[0.03] p-5 text-sm"
        : "mt-6 rounded-[1.4rem] border border-dashed border-white/10 p-5 text-sm text-white/50";
    }
  } catch {
    /* ignore offline status */
  }
}

async function loadVoices(sync = false) {
  try {
    voices = sync
      ? await invoke<Voice[]>("sync_voices")
      : await invoke<Voice[]>("available_voices");
  } catch {
    try {
      voices = await invoke<Voice[]>("list_voices");
    } catch {
      voices = [];
    }
    if (sync) showFeedback("error", "Falha ao sincronizar vozes da ElevenLabs.");
  }
  fillVoiceSelect();
  renderVoicesList();
}

async function loadHistory() {
  try {
    generations = await invoke<GenerationSummary[]>("list_generations");
    renderHistory();
  } catch (e) {
    showFeedback("error", String(e));
  }
}

async function onGenerate(event: Event) {
  event.preventDefault();
  clearFeedback();
  const btn = $("#btn-generate") as HTMLButtonElement | null;
  if (btn) {
    btn.disabled = true;
    btn.textContent = "Gerando...";
  }

  const values = formValues();
  try {
    const created = await invoke<GenerationCreated>("create_generation", {
      input: {
        text: values.text,
        voice_id: values.voice_id,
        model_id: values.model_id,
        output_format: values.output_format,
        language_code: values.language_code,
        quality_preset: values.quality_preset,
        stability: values.stability,
        similarity_boost: values.similarity_boost,
        style: values.style,
        speaker_boost: values.speaker_boost,
      },
    });
    recentGenerationId = created.id;
    showFeedback(
      "info",
      `Áudio #${created.id} gerado e salvo no histórico local (${created.character_count} chars).`,
    );
    const text = $("#text") as HTMLTextAreaElement | null;
    if (text) text.value = "";
    updateMeters();
    await loadHistory();
    setView("recentes");
  } catch (e) {
    showFeedback("error", String(e));
  } finally {
    if (btn) {
      btn.disabled = false;
      btn.textContent = "Gerar áudio";
    }
  }
}

window.addEventListener("DOMContentLoaded", () => {
  document.querySelectorAll<HTMLButtonElement>(".nav-link").forEach((btn) => {
    btn.addEventListener("click", () => {
      const view = (btn.dataset.view || "studio") as View;
      setView(view);
    });
  });

  $("#toggle-advanced")?.addEventListener("click", () => {
    advancedOpen = !advancedOpen;
    const panel = $("#advanced-panel");
    const label = $("#advanced-label");
    if (panel) panel.classList.toggle("hidden", !advancedOpen);
    if (label) label.textContent = advancedOpen ? "ocultar" : "mostrar";
  });

  $("#tts-form")?.addEventListener("submit", onGenerate);
  $("#btn-sync-voices")?.addEventListener("click", () => void loadVoices(true));
  $("#btn-refresh-history")?.addEventListener("click", () => void loadHistory());
  $("#recent-voice-search")?.addEventListener("input", (e) => {
    voiceSearch = (e.target as HTMLInputElement).value;
    renderVoicesList();
  });

  for (const id of [
    "text",
    "voice_id",
    "model_id",
    "language_code",
    "quality_preset",
    "output_format",
    "stability",
    "similarity_boost",
    "style",
    "speaker_boost",
  ]) {
    $(`#${id}`)?.addEventListener("input", updateMeters);
    $(`#${id}`)?.addEventListener("change", updateMeters);
  }

  setView("studio");
  updateMeters();
  void refreshStatus();
  void loadVoices(false);
  void loadHistory();
});
