import {
  Cloud,
  CloudDrizzle,
  CloudFog,
  CloudLightning,
  CloudRain,
  CloudSnow,
  CloudSun,
  Sun,
} from "lucide-react";

interface Props {
  icon: string;
  size?: number;
}

export function WeatherGlyph({ icon, size = 18 }: Props) {
  switch (icon) {
    case "sun":
      return <Sun size={size} color="#FFD166" />;
    case "cloud-sun":
      return <CloudSun size={size} color="#F7C97E" />;
    case "fog":
      return <CloudFog size={size} color="#9BA3B5" />;
    case "drizzle":
      return <CloudDrizzle size={size} color="#61DFFF" />;
    case "rain":
      return <CloudRain size={size} color="#61DFFF" />;
    case "snow":
      return <CloudSnow size={size} color="#DCEBFF" />;
    case "storm":
      return <CloudLightning size={size} color="#B89CFF" />;
    default:
      return <Cloud size={size} color="#A6AEC2" />;
  }
}
