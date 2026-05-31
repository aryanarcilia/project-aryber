import { Checkbox, Typography } from "antd";
import { LockOutlined } from "@ant-design/icons";
import type { MetadataField } from "../../types";

const { Text } = Typography;

interface Props {
  field: MetadataField;
  selected: boolean;
  onToggle: (key: string) => void;
}

export function FieldRow({ field, selected, onToggle }: Props) {
  return (
    <div
      className={`field-row ${selected ? "field-row--selected" : ""} ${!field.removable ? "field-row--locked" : ""}`}
      onClick={() => field.removable && onToggle(field.key)}
    >
      <div className="field-row__check">
        {field.removable ? (
          <Checkbox
            checked={selected}
            onChange={() => onToggle(field.key)}
            onClick={(e) => e.stopPropagation()}
          />
        ) : (
          <LockOutlined style={{ color: "#4a5568", fontSize: 12 }} />
        )}
      </div>

      <div className="field-row__key">
        <Text strong style={{ color: "#e2e8f0", fontSize: 13 }}>
          {field.key}
        </Text>
      </div>

      <div className="field-row__value">
        <Text
          copyable={{ text: field.value }}
          style={{
            color: "#94a3b8",
            fontSize: 12,
            fontFamily: "'SF Mono', 'Fira Code', monospace",
            wordBreak: "break-all",
            whiteSpace: "pre-wrap",
          }}
        >
          {field.value}
        </Text>
      </div>
    </div>
  );
}
