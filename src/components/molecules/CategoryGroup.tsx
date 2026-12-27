import { Badge } from "antd";
import { CategoryBadge } from "../atoms/CategoryBadge";
import { FieldRow } from "./FieldRow";
import type { MetadataField } from "../../types";

interface Props {
  category: string;
  fields: MetadataField[];
  selected: Set<string>;
  onToggle: (key: string) => void;
  onToggleCategory: (category: string) => void;
}

export function CategoryGroup({
  category,
  fields,
  selected,
  onToggle,
  onToggleCategory,
}: Props) {
  const removable = fields.filter((f) => f.removable);
  const allSelected = removable.length > 0 && removable.every((f) => selected.has(f.key));

  return (
    <div className="category-group">
      <button
        disabled={!removable.length}
        aria-pressed={allSelected}
        className={`category-group__header ${allSelected ? "category-group__header--all-selected" : ""}`}
        onClick={() => onToggleCategory(category)}
      >
        <CategoryBadge category={category} />
        <Badge
          count={fields.length}
          style={{ backgroundColor: "var(--line)", color: "var(--secondary)", boxShadow: "none", marginLeft: 6 }}
          overflowCount={999}
        />
        {removable.length > 0 && (
          <span className="category-group__hint">
            {allSelected ? "Deselect" : "Select"} all
          </span>
        )}
      </button>
      <div className="category-group__fields">
        {fields.map((field) => (
          <FieldRow
            key={field.key}
            field={field}
            selected={selected.has(field.key)}
            onToggle={onToggle}
          />
        ))}
      </div>
    </div>
  );
}
