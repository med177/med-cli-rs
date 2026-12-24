import argparse
import json
import sys
from pathlib import Path


def main() -> int:
    parser = argparse.ArgumentParser(description="JSON zorunlu alan doğrulayıcı")
    parser.add_argument("--file", required=True, help="JSON dosya yolu")
    parser.add_argument("--required", default="", help="Virgülle ayrılmış zorunlu anahtarlar")
    args = parser.parse_args()

    path = Path(args.file)
    if not path.is_file():
        print(f"Dosya bulunamadı: {path}", file=sys.stderr)
        return 1

    try:
        data = json.loads(path.read_text(encoding="utf-8-sig"))
    except Exception as exc:
        print(f"JSON ayrıştırma hatası: {exc}", file=sys.stderr)
        return 1

    if not isinstance(data, dict):
        print(f"Uyarı: Kök değer bir JSON nesnesi değil ({type(data).__name__}).")
        return 0

    required = [k.strip() for k in args.required.split(",") if k.strip()]
    missing = [k for k in required if k not in data]

    print(f"Dosya: {path}")
    print(f"Mevcut anahtarlar ({len(data)}): {', '.join(data.keys())}\n")
    for k, v in data.items():
        print(f"  - {k}: {type(v).__name__}")

    if missing:
        print(f"\nEKSİK ZORUNLU ANAHTARLAR: {', '.join(missing)}")
        return 1

    print("\nSonuç: Tüm zorunlu anahtarlar mevcut.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
