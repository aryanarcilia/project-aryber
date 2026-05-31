import { CheckCircleOutlined } from "@ant-design/icons";
import { CategoryGroup } from "../molecules/CategoryGroup";
import type { MetadataField } from "../../types";

interface Props {
  fields: MetadataField[];
  fileType: string;
  selected: Set<string>;
  onToggle: (key: string) => void;
  onToggleCategory: (category: string) => void;
}

export function MetadataPanel({ fields, fileType, selected, onToggle, onToggleCategory }: Props) {
  if (fields.length === 0) {
    const isImage = fileType.startsWith("Image");
    return (
      <div className="metadata-empty">
        <CheckCircleOutlined className="metadata-empty__icon" />
        <div className="metadata-empty__title">No metadata found</div>
        <div className="metadata-empty__desc">
          {isImage
            ? "All EXIF data was removed. The image pixels are untouched. Use Refetch to reload from disk."
            : "This file has no readable metadata, or all metadata was successfully removed."}
        </div>
      </div>
    );
  }

  const grouped: Record<string, MetadataField[]> = {};
  for (const field of fields) {
    (grouped[field.category] ??= []).push(field);
  }

  return (
    <div className="metadata-panel">
      {Object.entries(grouped).map(([category, groupFields]) => (
        <CategoryGroup
          key={category}
          category={category}
          fields={groupFields}
          selected={selected}
          onToggle={onToggle}
          onToggleCategory={onToggleCategory}
        />
      ))}
    </div>
  );
}
