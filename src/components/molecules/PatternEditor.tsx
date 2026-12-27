import { useState } from "react";
import { Alert, Button, Input, Modal, Tag } from "antd";
import { defaultPatterns } from "../../config/patterns";

interface Props {
  patterns: string[];
  onChange: (patterns: string[]) => void;
  onClose: () => void;
}

export function PatternEditor({ patterns, onChange, onClose }: Props) {
  const [draft, setDraft] = useState(patterns);
  const [undo, setUndo] = useState<string[]>();
  const [selected, select] = useState<string[]>([]);
  const [query, search] = useState("");
  const [input, type] = useState("");
  const visible = draft.filter(p => p.toLowerCase().includes(query.trim().toLowerCase()));
  const additions = input.split(/[\n,]+/).map(v => v.trim()).filter(Boolean);
  const invalid = additions.some(p => p === "*" || p.includes("/") || p.slice(1).includes("*"));
  const edit = (next: string[]) => {
    setUndo(draft);
    setDraft(next);
    select([]);
  };
  const remove = () => edit(draft.filter(p => !selected.includes(p)));
  const combined = [...new Set([...draft, ...additions])];
  const add = () => {
    if (!invalid && additions.length) {
      edit(combined);
      type("");
      search("");
    }
  };
  return (
    <Modal open title="Scan patterns" width={640} onCancel={onClose}
      footer={<div className="tools-row">
        <Button onClick={() => { edit(defaultPatterns); type(""); search(""); }}>Restore defaults</Button>
        <Button disabled={!undo} onClick={() => { if (undo) setDraft(undo); setUndo(undefined); select([]); }}>Undo</Button>
        <span className="spacer" />
        <Button onClick={onClose}>Cancel</Button>
        <Button type="primary" disabled={invalid} onClick={() => { onChange(combined); onClose(); }}>Done</Button>
      </div>}>
      <p>Choose tags to remove from the next scan. Files on disk stay unchanged.</p>
      <Input allowClear placeholder="Filter patterns" value={query}
        onChange={e => { search(e.target.value); select([]); }} />
      <div className="tools-row">
        <Button size="small" onClick={() => select(visible)}>{query ? "Select all visible" : "Select all"}</Button>
        <Button size="small" disabled={!selected.length} onClick={() => select([])}>Deselect all</Button>
        <Button size="small" disabled={!selected.length} onClick={remove}>Remove selected ({selected.length})</Button>
        <Button size="small" danger disabled={!draft.length} onClick={() => { edit([]); search(""); type(""); }}>Clear all ({draft.length})</Button>
      </div>
      <div className="pattern-editor" tabIndex={0} aria-label="Pattern tags" role="group"
        onKeyDown={e => {
          if (selected.length && (e.key === "Delete" || e.key === "Backspace")) { e.preventDefault(); remove(); }
        }}>
        {visible.map(p => <Tag key={p} closable onClose={e => { e.preventDefault(); edit(draft.filter(v => v !== p)); }}
          color={selected.includes(p) ? "orange" : p.startsWith("*") ? "purple" : "default"}>
          <button aria-pressed={selected.includes(p)} onClick={() => select(selected.includes(p)
            ? selected.filter(v => v !== p) : [...selected, p])}>{selected.includes(p) && "✓ "}{p}</button>
        </Tag>)}
        {!visible.length && <small>{draft.length ? "No matching tags" : "Add patterns to enable scanning."}</small>}
      </div>
      <div className="tools-row">
        <Input.TextArea autoSize={{ minRows: 1, maxRows: 3 }} placeholder="Paste names or suffixes, e.g. .cache, *.log"
          value={input} onChange={e => type(e.target.value)}
          onPressEnter={e => { if (!e.shiftKey) { e.preventDefault(); add(); } }} />
        <Button onClick={add} disabled={!additions.length || invalid}>Add</Button>
      </div>
      {invalid && <Alert type="warning" title="Use a name or a leading * followed by a suffix. Paths and * alone are invalid." />}
    </Modal>
  );
}
