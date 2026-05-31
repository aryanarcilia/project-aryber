import { useState, useRef } from "react";
import { Tag, Input, Tooltip } from "antd";
import type { InputRef } from "antd";
import { PlusOutlined } from "@ant-design/icons";

interface Props {
  patterns: string[];
  onChange: (patterns: string[]) => void;
}

export function PatternEditor({ patterns, onChange }: Props) {
  const [inputVisible, setInputVisible] = useState(false);
  const [inputValue, setInputValue] = useState("");
  const inputRef = useRef<InputRef | null>(null);

  const handleClose = (removed: string) => {
    onChange(patterns.filter((p) => p !== removed));
  };

  const showInput = () => {
    setInputVisible(true);
    setTimeout(() => inputRef.current?.focus(), 0);
  };

  const handleConfirm = () => {
    const v = inputValue.trim();
    if (v && !patterns.includes(v)) {
      onChange([...patterns, v]);
    }
    setInputVisible(false);
    setInputValue("");
  };

  return (
    <div className="pattern-editor">
      {patterns.map((p) => (
        <Tooltip key={p} title={p.startsWith("*") ? `Files ending in "${p.slice(1)}"` : `Directories/files named "${p}"`}>
          <Tag
            closable
            onClose={() => handleClose(p)}
            color={p.startsWith("*") ? "geekblue" : "default"}
            style={{ marginBottom: 4 }}
          >
            {p}
          </Tag>
        </Tooltip>
      ))}

      {inputVisible ? (
        <Input
          ref={inputRef}
          size="small"
          value={inputValue}
          onChange={(e) => setInputValue(e.target.value)}
          onBlur={handleConfirm}
          onPressEnter={handleConfirm}
          placeholder="e.g. .cache or *.log"
          style={{ width: 160, marginBottom: 4 }}
        />
      ) : (
        <Tag
          icon={<PlusOutlined />}
          onClick={showInput}
          style={{ cursor: "pointer", border: "1px dashed #2e3347", background: "transparent", color: "#64748b", marginBottom: 4 }}
        >
          Add pattern
        </Tag>
      )}
    </div>
  );
}
