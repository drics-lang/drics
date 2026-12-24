import json
import os
import sys
import urllib.error
import urllib.parse
import urllib.request


def main(city):
    base, key = os.environ.get("WEATHER_URL"), os.environ.get("WEATHER_KEY")
    if not base or not key:
        print("WEATHER_URL and WEATHER_KEY must be set", file=sys.stderr)
        return 1
    url = base.rstrip("/") + "/v1/current?" + urllib.parse.urlencode({"city": city})
    req = urllib.request.Request(url, headers={"authorization": "Bearer " + key})
    try:
        with urllib.request.urlopen(req, timeout=10) as r:
            status, body = r.status, r.read()
    except urllib.error.HTTPError as e:
        status, body = e.code, e.read()
    except OSError as e:
        print(f"no answer: {e}", file=sys.stderr)
        return 1
    if status == 404:
        print(f"unknown city: {city}", file=sys.stderr)
        return 2
    if status == 401:
        print("bad key", file=sys.stderr)
        return 3
    if status != 200:
        print(f"status {status}", file=sys.stderr)
        return 1
    try:
        w = json.loads(body)
        line = f"{w['city']}: {float(w['temp_c']):.1f} C, {w['conditions']}, wind {round(float(w['wind_kph']))} km/h"
    except (ValueError, KeyError, TypeError) as e:
        print(f"bad answer: {e}", file=sys.stderr)
        return 1
    print(line)
    return 0


sys.exit(main(sys.argv[1]))
