# A real Grafana, provisioned by a real lemonfiber

Never merged. A push runs the workflow with what `run.json` says:

- `run`, `commit` and `artifact`: the run of this repository whose artifact holds the Linux `lemonfiber`, the commit it ran on, and that artifact's name. A `run` of 0 builds that commit here, with `bundle` in it.
- `bundle`: the commit of lemonfiber-plugins that program embeds.
- `services`: the plugins installed beside the `library` form, for the numbers they share.
- `real`: `true` runs `live/proof.py`. `false` rehearses every step around it and starts nothing.

The artifact `grafana-live` holds the log, the log of each container and of the hosted job, what every panel's query answered, a picture of each dashboard and a table of each number as the service says it and as Grafana answers it. `live/needs.py` stops the job before it starts where something is missing. Gatus is proved first, and the other six only where that held. `live/leaks.py` takes out any file holding a secret first.

`live/run.sh <lemonfiber>` runs the same proof with Gatus alone in a Docker engine of its own.
