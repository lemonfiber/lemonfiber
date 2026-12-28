# A real Grafana, provisioned by a real lemonfiber

Never merged. A push runs the workflow with what `run.json` says:

- `run` and `artifact`: the run of this repository whose artifact holds the Linux `lemonfiber`, and that artifact's name.
- `real`: `true` runs `live/proof.py` with all seven services that share numbers. `false` rehearses every step around it and starts nothing.

The artifact `grafana-live` holds the log, a picture of each dashboard and `numbers.md`, each number as the service says it and as Grafana answers it. `live/leaks.py` takes out any file holding a secret first.

`live/run.sh <lemonfiber>` runs the same proof with Gatus alone in a Docker engine of its own.
