import { Tag } from "antd";
import {
  FileImageOutlined,
  FilePdfOutlined,
  VideoCameraOutlined,
  FileTextOutlined,
  FileOutlined,
} from "@ant-design/icons";

const CONFIG: Record<string, { color: string; icon: React.ReactNode }> = {
  Image: { color: "blue", icon: <FileImageOutlined /> },
  "Image (HEIC)": { color: "blue", icon: <FileImageOutlined /> },
  PDF: { color: "red", icon: <FilePdfOutlined /> },
  Video: { color: "purple", icon: <VideoCameraOutlined /> },
  Office: { color: "green", icon: <FileTextOutlined /> },
};

interface Props {
  fileType: string;
}

export function FileTypeBadge({ fileType }: Props) {
  const cfg = CONFIG[fileType] ?? { color: "default", icon: <FileOutlined /> };
  return (
    <Tag color={cfg.color} icon={cfg.icon}>
      {fileType}
    </Tag>
  );
}
