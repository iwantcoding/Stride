import json
import os
import tempfile
import urllib.error
import urllib.request
import zipfile
from pathlib import Path
from urllib.parse import urlsplit


MANIFEST_URL = "https://sober.vinegarhq.org/update"
OUTPUT_DIR = Path.home() / "Projects" / "Stride" / "private" / "Bundles"
APK_URL_TO_FILENAME = {
    "base.apk": "base.apk",
    "split_config.x86_64.apk": "split_config.x86_64.apk",
}
MANIFEST_HEADERS = {
    "sober_version": "s0128-20136-x86_64-gnu",
    "sober_previous_app_version": "none",
    "sober_retry_due_to_install_error": "NoError",
}
CHUNK_SIZE = 1024 * 1024
TIMEOUT_SECONDS = 60


class HTTPSOnlyRedirectHandler(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        if urlsplit(newurl).scheme.lower() != "https":
            raise urllib.error.URLError("Refusing non-HTTPS redirect")
        return super().redirect_request(req, fp, code, msg, headers, newurl)


def open_https(url: str, headers: dict[str, str] | None = None):
    if urlsplit(url).scheme.lower() != "https":
        raise ValueError(f"Refusing non-HTTPS URL: {url}")

    opener = urllib.request.build_opener(HTTPSOnlyRedirectHandler())
    opener.addheaders = []
    request = urllib.request.Request(url)
    if headers:
        request.headers.update(headers)
    return opener.open(
        request,
        timeout=TIMEOUT_SECONDS,
    )


def fetch_manifest() -> dict:
    with open_https(MANIFEST_URL, MANIFEST_HEADERS) as response:
        if response.status != 200:
            raise RuntimeError(f"Manifest request returned HTTP {response.status}")
        manifest = json.load(response)

    if not isinstance(manifest, dict):
        raise RuntimeError("Update manifest must be a JSON object")
    if manifest.get("action") != "none":
        raise RuntimeError(
            f"Sober update manifest action is not 'none': {manifest.get('action')!r}"
        )

    urls = manifest.get("urls")
    if not isinstance(urls, dict):
        raise RuntimeError("Update manifest is missing its 'urls' object")

    bundle_urls = {}
    for manifest_name in APK_URL_TO_FILENAME:
        url = urls.get(manifest_name)
        if not isinstance(url, str) or not url:
            raise RuntimeError(f"Update manifest is missing URL for {manifest_name}")
        if urlsplit(url).scheme.lower() != "https":
            raise RuntimeError(f"Manifest provided a non-HTTPS URL for {manifest_name}")
        bundle_urls[manifest_name] = url
    return bundle_urls


def download_apk(url: str, destination: Path) -> int:
    temporary_path = None
    try:
        with open_https(url) as response:
            if response.status != 200:
                raise RuntimeError(
                    f"Download of {destination.name} returned HTTP {response.status}"
                )
            with tempfile.NamedTemporaryFile(
                mode="wb",
                prefix=f".{destination.name}.",
                suffix=".part",
                dir=destination.parent,
                delete=False,
            ) as output:
                temporary_path = Path(output.name)
                total_bytes = 0
                while True:
                    chunk = response.read(CHUNK_SIZE)
                    if not chunk:
                        break
                    output.write(chunk)
                    total_bytes += len(chunk)

        if total_bytes == 0:
            raise RuntimeError(f"Downloaded {destination.name} is empty")

        with zipfile.ZipFile(temporary_path) as apk:
            corrupt_entry = apk.testzip()
        if corrupt_entry is not None:
            raise RuntimeError(
                f"Downloaded {destination.name} has a corrupt ZIP entry: {corrupt_entry}"
            )

        os.replace(temporary_path, destination)
        temporary_path = None
        return total_bytes
    finally:
        if temporary_path is not None:
            temporary_path.unlink(missing_ok=True)


def main() -> None:
    bundle_urls = fetch_manifest()
    OUTPUT_DIR.mkdir(parents=True, exist_ok=True)

    for manifest_name, url in bundle_urls.items():
        filename = APK_URL_TO_FILENAME[manifest_name]
        destination = OUTPUT_DIR / filename
        size = download_apk(url, destination)
        print(f"[OK] {filename}: {size:,} bytes -> {destination}")


if __name__ == "__main__":
    main()
