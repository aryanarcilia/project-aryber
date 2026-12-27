import { useEffect, useState } from "react";
import { Alert, Button, InputNumber, Segmented, Select, Slider, Spin, Switch, Tag, message } from "antd";
import { ArrowDown, Check, ChevronDown, Cpu, Fan, Gauge, Laptop, Monitor, Thermometer } from "lucide-react";
import { invoke, isTauri } from "@tauri-apps/api/core";

type DisplayState = {
  switching: boolean; canRestore: boolean; active: boolean; requested: boolean; recovering: boolean; external: number; keep: boolean;
  available: boolean; verified: boolean; conflict: boolean; error: string; remaining: number;
};
type FanState = { id: number; min: number; max: number; actual: number; mode: number };
type Sample = {
  model: string; fans: FanState[]; temps: Record<string, number>; load?: number;
  thermalAlert: boolean; connected: boolean;
};
type Controller = {
  status: "approval" | "ready" | "install" | "conflict" | "preview" | "outdated";
  active: boolean; pending: boolean; message: string; restore?: boolean; profile?: Profile | null;
};
type Profile = { focus: string; low: number; high: number; minRPM: number; maxRPM: number; fan: number };

function control<T>(action: string, payload?: unknown) {
  return invoke<T>("hardware_control", { action, payload });
}

function usePolling<T>(read: () => Promise<T>) {
  const [data, setData] = useState<T>();
  const [error, setError] = useState("");
  useEffect(() => {
    if (!isTauri()) return;
    let live = true;
    let timer = 0;
    const poll = async () => {
      try {
        const result = await read();
        if (live) { setData(result); setError(""); }
      } catch (e) { if (live) setError(String(e)); }
      if (live) timer = window.setTimeout(poll, 1000);
    };
    void poll();
    return () => { live = false; clearTimeout(timer); };
  }, [read]);
  const run = async (action: string, payload?: unknown) => {
    try { await control(action, payload); setData(await read()); }
    catch (e) { setError(String(e)); }
  };
  return { data, run, error: isTauri() ? error : "Open the Aryber desktop app to access your Mac." };
}

const displayInfo = () => control<DisplayState>("display");
const sensorInfo = async () => {
  const sample = await invoke<Sample>("read_sensors");
  const controller = await control<Controller>("status");
  return { sample, controller };
};

export function DisplayPage() {
  const { data: d, run, error } = usePolling(displayInfo);
  if (!d) return error ? <Alert title={error} type="info" /> : <Spin />;
  const restore = d.requested || d.recovering || d.canRestore;
  return <section className="panel hardware display-panel">
    <div className="section-head"><h2><Laptop />Built-in display</h2><Tag color={d.active ? "green" : "default"}>{d.switching ? "Switching…" : d.active ? "Active" : "Inactive"}</Tag></div>
    <div className="display-visual">
      <div><Laptop size={68} /><strong>MacBook</strong><small>{d.active ? "On" : "Off"}</small></div>
      <div><Monitor size={68} /><strong>External displays</strong><small>{d.external} active</small></div>
    </div>
    <div className="section-head">
      <div><strong>Keep off after unlock</strong><p>Resume after wake when an external screen is active. Disconnecting it brings the built-in display back.</p></div>
      <Switch aria-label="Keep off after unlock" checked={d.keep} onChange={v => run("displayKeep", v)} />
    </div>
    {(error || d.error) && <Alert type="warning" title={error || d.error} />}
    {d.conflict ? <Alert type="info" title="Standalone DisplayOff is running. Quit it before switching displays here." />
      : !d.available ? <Alert title="Display switching is unavailable in this session." type="info" />
      : !d.external ? <Alert title="Connect an active external display first." type="info" />
      : <p>{d.verified ? "Use the menu bar shortcut to turn the display back on at any time."
        : "The first switch is a 15-second test. The built-in display will turn back on automatically."}</p>}
    <Button type="primary" size="large" loading={d.switching} disabled={d.switching || (!restore && (!d.available || !d.external || !d.active || d.conflict))}
      onClick={() => run(restore ? "displayOn" : "displayOff")}>
      {d.switching ? (d.requested ? "Turning off…" : "Turning on…") : restore ? "Turn back on" + (d.remaining ? " · " + d.remaining + "s" : "") : d.verified ? "Turn off built-in display" : "Test for 15 seconds"}
    </Button>
  </section>;
}

const gpu = (key: string) => key === "TCGC" || /^T[Gg]/.test(key);
const label = (key: string) => {
  if (key === "load") return "CPU usage";
  if (key === "TCGC") return "GPU · Integrated (TCGC)";
  if (key === "TC0P") return "CPU · Proximity (TC0P)";
  if (/^TC[1-9]C$/.test(key)) return "CPU · Core " + key[2] + " (" + key + ")";
  return (gpu(key) ? "GPU" : "CPU") + " · " + key;
};
const display = (value?: number, unit = " °C") => value == null ? "—" : value.toFixed(1) + unit;

function bounds(fans: FanState[], id: number) {
  const group = fans.filter(f => id === -1 || f.id === id);
  return { minRPM: Math.max(500, ...group.map(f => f.min)), maxRPM: Math.min(30000, ...group.map(f => f.max)) };
}

function initial(sample: Sample, fan: number): Profile {
  const fallback = { fan, focus: sample.temps.TCXC ? "TCXC" : Object.keys(sample.temps)[0] ?? "load",
    low: 50, high: 80, ...bounds(sample.fans, fan) };
  if (fallback.focus === "load") fallback.low = 20;
  try {
    const saved = JSON.parse(localStorage.getItem("aryber.curve." + sample.model + "." + fan) ?? "null");
    if (saved?.fan === fan && typeof saved.focus === "string" &&
      [saved.low, saved.high, saved.minRPM, saved.maxRPM].every(Number.isFinite)) return saved;
  } catch { /* Ignore an incomplete preference. */ }
  return fallback;
}

type ControlProps = { sample: Sample; controller: Controller; run: (action: string, payload?: unknown) => Promise<void> };

function Meter({ value, max = 100 }: { value?: number; max?: number }) {
  const width = value == null || !max ? 0 : Math.min(100, Math.max(0, value / max * 100));
  return <div className="meter" aria-hidden><div style={{ width: width + "%" }} /></div>;
}

function Sensors({ sample }: { sample: Sample }) {
  const [expanded, setExpanded] = useState(false);
  const keys = Object.keys(sample.temps).sort();
  const cpuKey = sample.temps.TCXC != null ? "TCXC" : keys.find(k => !gpu(k));
  const gpuKey = sample.temps.TCGC != null ? "TCGC" : keys.find(gpu);
  // Keep the summary and focus selectors stable as the live rankings change.
  const ranked = expanded ? keys.filter(k => Number.isFinite(sample.temps[k]))
    .sort((a, b) => sample.temps[b] - sample.temps[a] || a.localeCompare(b)) : [];
  const readings = [
    { name: "CPU temperature", value: sample.temps[cpuKey ?? ""], unit: " °C", Icon: Thermometer },
    { name: "GPU temperature", value: sample.temps[gpuKey ?? ""], unit: " °C", Icon: Cpu },
    { name: "CPU usage", value: sample.load, unit: "%", Icon: Gauge },
  ];
  return <section className="panel sensor-panel">
    <div className="sensor-summary">
      {readings.map(({ name, value, unit, Icon }) => <div key={name}>
        <div className="section-head"><span><Icon />{name}</span><strong>{display(value, unit)}</strong></div>
        <Meter value={value} />
      </div>)}
      <button className="link chip" aria-expanded={expanded} aria-controls="temperature-sensors" onClick={() => setExpanded(!expanded)}>
        {expanded ? "Hide sensors" : "All sensors"} <ChevronDown />
      </button>
    </div>
    <div className="sensor-details" id="temperature-sensors" hidden={!expanded}>
      <div className="section-head">
        <strong>Temperature sensors ({ranked.length})</strong>
        <span>Highest first <ArrowDown size={14} aria-hidden /></span>
      </div>
      <ol className="sensor-list" aria-label="Sensors by descending temperature">
        {ranked.map((key, index) => <li key={key}>
          <small aria-hidden>{index + 1}</small>
          <span>{label(key)}</span>
          <Meter value={sample.temps[key]} max={125} />
          <strong>{display(sample.temps[key])}</strong>
        </li>)}
      </ol>
      {expanded && !ranked.length && <small>No temperature sensors available.</small>}
    </div>
  </section>;
}

interface RangeProps {
  title: string;
  unit: string;
  min: number;
  max: number;
  values: [number, number];
  disabled: boolean;
  onChange: (low: number, high: number) => void;
}

function RangeBar({ title, unit, min, max, values, disabled, onChange }: RangeProps) {
  const [low, high] = values;
  return <div className="range-bar">
    <div className="section-head">
      <strong>{title}</strong>
      <div className="range-values">
        <InputNumber aria-label={title + " minimum"} disabled={disabled} controls={false} value={low}
          min={min} max={high - 1} precision={0}
          onChange={v => { if (v != null && v >= min && v < high) onChange(v, high); }} />
        <span>–</span>
        <InputNumber aria-label={title + " maximum"} disabled={disabled} controls={false} value={high}
          min={low + 1} max={max} precision={0}
          onChange={v => { if (v != null && v <= max && v > low) onChange(low, v); }} />
        <span>{unit}</span>
      </div>
    </div>
    <Slider range disabled={disabled} min={min} max={max} step={1} value={values}
      ariaLabelForHandle={[title + " minimum slider", title + " maximum slider"]}
      tooltip={{ formatter: v => v + " " + unit }}
      onChange={([lo, hi]) => { if (lo < hi) onChange(lo, hi); }} />
    <div className="section-head"><small>{min} {unit}</small><small>{max} {unit}</small></div>
  </div>;
}

function FanEditor({ sample, controller, run, fan }: ControlProps & { fan: number }) {
  const [draft, setProfile] = useState(() => initial(sample, fan));
  // A curve restored at launch can differ from the last saved draft.
  const applied = controller.active && controller.profile?.fan === fan;
  const profile = applied && controller.profile ? controller.profile : draft;
  const [messages, holder] = message.useMessage();
  const { low, high, focus, minRPM, maxRPM } = profile;
  const group = sample.fans.filter(f => fan === -1 || f.id === fan);
  const name = fan === -1 ? "All fans" : "Fan " + (fan + 1);
  const load = focus === "load";
  const unit = load ? "%" : "°C";
  const value = load ? sample.load : sample.temps[focus];
  const range = bounds(sample.fans, fan);
  const supported = group.length > 0 && group.every(f => f.min > 0) && range.minRPM < range.maxRPM;
  const valid = supported && low >= 0 && low < high && high <= (load ? 100 : 125)
    && minRPM >= range.minRPM && minRPM < maxRPM && maxRPM <= range.maxRPM;
  const locked = controller.active || controller.pending;
  const allowed = valid && value != null && !sample.thermalAlert && sample.fans.every(f => f.mode === 0) &&
    Object.values(sample.temps).every(t => t < 90) && controller.status === "ready";
  const fraction = value == null || !valid ? 0 : Math.min(1, Math.max(0, (value - low) / (high - low)));
  const target = Math.round(minRPM + fraction * (maxRPM - minRPM));
  const sensors = Object.keys(sample.temps).sort();
  const cpuKeys = sensors.filter(k => !gpu(k));
  const gpuKeys = sensors.filter(gpu);
  const kind = load ? "load" : gpu(focus) ? "gpu" : "cpu";
  const options = kind === "gpu" ? gpuKeys : cpuKeys;
  const focusOptions = [
    { value: "cpu", text: "CPU °C", disabled: !cpuKeys.length },
    { value: "gpu", text: "GPU °C", disabled: !gpuKeys.length },
    { value: "load", text: "CPU %", disabled: false },
  ].map(({ value, text, disabled }) => ({
    value, disabled, label: <span>{kind === value && <Check size={16} strokeWidth={3} aria-hidden />}{text}</span>,
  }));
  const changeFocus = (next: string) => setProfile({
    ...profile, focus: next, ...(load !== (next === "load") ? { low: next === "load" ? 20 : 50, high: 80 } : {}),
  });
  const save = () => {
    localStorage.setItem("aryber.curve." + sample.model + "." + fan, JSON.stringify(profile));
    messages.success(name + " curve saved on this Mac.");
  };
  return <section className="panel fan-section" aria-label={name}>
    {holder}
    <div className="section-head">
      <h2><span className="tile"><Fan /></span>{name}</h2>
      <Tag color={applied ? "green" : "orange"}>{applied ? "Applied" : "Preview"}</Tag>
    </div>
    <div className="fan-speeds">
      {group.map(f => <div key={f.id}>
        <div className="section-head">
          <span>{fan === -1 && "Fan " + (f.id + 1) + " · "}{[0, 3].includes(f.mode) ? "System Auto" : f.mode === 1 ? "Manual" : "Unknown mode"}</span>
          <strong>{f.actual} RPM</strong>
        </div>
        <Meter value={f.actual} max={f.max} />
      </div>)}
    </div>
    <div className="focus-setup">
      <Segmented block value={kind} disabled={locked} aria-label={name + " focus"}
        options={focusOptions}
        onChange={v => changeFocus(v === "load" ? "load" : v === "gpu" ?
          (gpuKeys.includes("TCGC") ? "TCGC" : gpuKeys[0]) : (cpuKeys.includes("TCXC") ? "TCXC" : cpuKeys[0]))} />
      <div className="section-head">
        {load ? <span>CPU usage · All cores</span> :
          <Select aria-label={name + " sensor"} value={focus} disabled={locked} onChange={changeFocus}
            options={options.map(key => ({ value: key, label: label(key) }))} />}
        <strong>{display(value, " " + unit)}</strong>
      </div>
    </div>
    {valid ? <>
      <RangeBar title={load ? "CPU usage" : "Temperature"} unit={unit} min={0} max={load ? 100 : 125}
        values={[low, high]} disabled={locked} onChange={(low, high) => setProfile({ ...profile, low, high })} />
      <RangeBar title="Fan speed" unit="RPM" min={range.minRPM} max={range.maxRPM}
        values={[minRPM, maxRPM]} disabled={locked} onChange={(minRPM, maxRPM) => setProfile({ ...profile, minRPM, maxRPM })} />
      <div className="curve-plot">
        <svg viewBox="0 0 148 44" role="img" aria-label="Linear fan speed preview">
          <path d="M6 37 H29 L119 7 H142" stroke="var(--accent)" strokeWidth="2.5" strokeLinejoin="round" fill="none" />
          {value != null && <circle cx={29 + fraction * 90} cy={37 - fraction * 30} r="5" fill="var(--accent)" stroke="var(--panel)" strokeWidth="2" />}
        </svg>
        <div><small>Target speed</small><strong>{value == null ? "Sensor unavailable" : target + " RPM"}</strong></div>
      </div>
    </> : <Alert type="warning" title={supported ? "Saved range is outside current limits." : "Fan limits unavailable."}
      action={supported && <Button disabled={locked} onClick={() => setProfile({ ...profile, low: load ? 20 : 50, high: 80, ...range })}>Reset</Button>} />}
    <div className="fan-actions">
      <Button disabled={locked || !valid} type={controller.status === "ready" ? "default" : "primary"} onClick={save}>Save curve</Button>
      <Button type="primary" disabled={locked || !allowed}
        onClick={() => { save(); void run("apply", profile); }}>Apply</Button>
    </div>
  </section>;
}

function FanWorkspace({ sample, controller, run }: ControlProps) {
  const [linked, setLinked] = useState(() => localStorage.getItem("aryber_fans_linked") === "on");
  const locked = controller.active || controller.pending;
  const together = (controller.active && controller.profile ? controller.profile.fan === -1 : linked) && sample.fans.length > 1;
  return <div className="fan-workspace">
    <div className="section-head fan-heading">
      <h2>Fan Control <small>{sample.model}</small></h2>
      <div>
        {sample.fans.length > 1 && <Segmented value={together ? "linked" : "separate"} disabled={locked}
          aria-label="Fan grouping" options={[{ value: "separate", label: "Per fan" }, { value: "linked", label: "All fans" }]}
          onChange={v => {
            setLinked(v === "linked");
            localStorage.setItem("aryber_fans_linked", v === "linked" ? "on" : "off");
          }} />}
        {controller.status === "install" && <Button onClick={() => run("install")}>Install helper</Button>}
        <Button disabled={!locked && !controller.restore} loading={controller.pending} onClick={() => run("auto")}>System Auto</Button>
      </div>
    </div>
    {controller.message && <Alert title={controller.message} type="warning" />}
    {(sample.thermalAlert || Object.values(sample.temps).some(t => t >= 90)) && <Alert type="warning" title="Thermal protection is active. Keep system control enabled." />}
    {controller.status === "conflict" && <Alert title="Another fan utility is running. Restore automatic mode there, then quit it before applying a curve." type="info" />}
    {controller.status === "preview" && <small className="fan-note">Live monitoring and curve preview · Run <code>./scripts/install-local.sh</code> to enable fan control on this Mac.</small>}
    {controller.status === "outdated" && <Alert title="The fan helper is paired with a different Aryber build. Run ./scripts/install-local.sh again." type="info" />}
    {controller.status === "approval" && <Alert title="Allow Aryber in System Settings → Login Items & Extensions." type="info" />}
    {controller.status === "ready" && !locked && sample.fans.some(f => f.mode !== 0) &&
      <Alert title="Restore automatic mode in the current controller before applying a curve." type="warning" />}
    {controller.restore && !locked && <small className="fan-note">Aryber will restore the last applied curve when it opens or the Mac wakes. Choose System Auto to cancel.</small>}
    <Sensors sample={sample} />
    {!sample.fans.length && <Alert title={sample.connected ? "No readable fans on this Mac." : "Hardware sensors unavailable."} type="info" />}
    <div className="fan-cards" hidden={together}>
      {sample.fans.map(f => <FanEditor key={f.id} fan={f.id} sample={sample} controller={controller} run={run} />)}
    </div>
    {sample.fans.length > 1 && <div className="fan-cards" hidden={!together}>
      <FanEditor fan={-1} sample={sample} controller={controller} run={run} />
    </div>}
  </div>;
}

export function FanPage() {
  const { data, run, error } = usePolling(sensorInfo);
  if (!data) return error ? <Alert title={error} type="info" /> : <Spin />;
  return <>
    {error && <Alert type="error" title={error} />}
    <FanWorkspace key={data.sample.model} {...data} run={run} />
  </>;
}
