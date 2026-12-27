import { Button, Switch } from "antd";
import { ChevronRight } from "lucide-react";

import { defaultPatterns, groups } from "../../config/patterns";

interface Props {
  patterns: string[];
  onChange: (patterns: string[]) => void;
  onEdit: () => void;
  onOpen?: () => void;
  busy: boolean;
}

export function ScanCategories({ patterns, onChange, onEdit, onOpen, busy }: Props) {
  const allOn = defaultPatterns.every(p => patterns.includes(p));
  return (
    <section className="panel categories">
      <div className="section-head">
        <h2>{onOpen ? "Project Cleaner" : "Scan categories"}</h2>
        <button disabled={busy} className="link chip" onClick={onEdit}>
          {patterns.length} patterns <ChevronRight />
        </button>
      </div>
      <div className="category-list">
        {groups.map(({ name, Icon, patterns: group }) => {
          const included = group.filter(p => patterns.includes(p));
          const partial = included.length > 0 && included.length < group.length;
          return (
            <label key={name} className="scan-category" title={group.join(", ")}>
              <span className="tile"><Icon /></span>
              <span><strong>{name}{partial && ` (${included.length}/${group.length})`}</strong>
                <small>{group.join(", ")}</small>
              </span>
              <Switch aria-label={name} disabled={busy} checked={included.length > 0}
                onChange={checked => onChange(checked ? [...patterns, ...group] : patterns.filter(p => !group.includes(p)))} />
            </label>
          );
        })}
      </div>
      <div className="category-footer">
        <button className="link" disabled={busy} onClick={() => onChange(allOn
          ? patterns.filter(p => !defaultPatterns.includes(p))
          : [...new Set([...patterns, ...defaultPatterns])])}>{allOn ? "Disable all" : "Enable all"}</button>
        {onOpen
          ? <Button onClick={onOpen}>Open cleaner <ChevronRight /></Button>
          : <Button onClick={onEdit} disabled={busy}>Edit patterns</Button>}
      </div>
    </section>
  );
}
