codes! {
    /// Raised when a service never reached a state that starting could accept.
    NEVER_SETTLED = "LIFE-1" {
        severity: Error,
        status: 500,
        leaves: NeverSettled,
        since: "0.1.0",
        meaning: "A service never reached a state that starting could accept, so the run did not \
            finish starting.",
        remedy: "Look at what the service said, then start it again: lemonfiber logs \
            <service>.",
        household: fault,
    }
    /// Raised when stopping would take a service out from under a form still running.
    STILL_NEEDED = "LIFE-2" {
        severity: Error,
        status: 500,
        since: "0.8.0",
        meaning: "Stopping would take services out from under another form that is still \
            running. Nothing was stopped.",
        remedy: "Stop both if neither is wanted, or leave both up. A service two forms reach \
            belongs to whichever you are using.",
        household: fault,
    }
    /// Another run is already working on this stack.
    ALREADY_WORKING = "LIFE-3" {
        severity: Error,
        status: 409,
        since: "0.8.0",
        meaning: "Another lemonfiber run is already working on this stack, so this one stopped \
            before doing anything. Two runs issuing commands about the same containers leave the \
            stack in a state neither asked for.",
        remedy: "Wait for the other run to finish, then run this again. If you are sure that run \
            is gone, --force takes the stack from it.",
        household: fault,
    }
    /// Fetching images is switched off, so there was nothing to fetch with.
    REGISTRY_REFUSED = "LIFE-4" {
        severity: Error,
        status: 400,
        since: "0.10.0",
        meaning: "Fetching images is switched off, so nothing was fetched. \
            LEMONFIBER_REACH_REGISTRY is off, so this machine asks no registry for anything: a \
            start uses the images already here, and a service whose image is missing will not \
            start.",
        remedy: "Turn fetching back on with lemonfiber config set LEMONFIBER_REACH_REGISTRY \
            on, then run this again.",
        household: fault,
    }
    /// Raised when a start was asked for over a data location that is not there.
    NO_DATA_LOCATION = "LIFE-5" {
        severity: Error,
        status: 500,
        since: "0.15.0",
        meaning: "The data location is not there, so nothing was started. Starting over a \
            location that is not mounted does not fail — the engine makes the directory on \
            whatever is underneath the mount point, usually the system disk, and the stack then \
            files a second library into it while the real one is offline.",
        remedy: "Connect the drive or mount holding the data location, then start again. If it \
            has moved for good, run setup and choose where it is now.",
        household: fault,
    }
    /// Raised when the stack's own location is not on the machine being operated.
    ABSENT_THERE = "LIFE-6" {
        severity: Error,
        status: 500,
        since: "0.15.0",
        meaning: "A remote Docker context is in force, and the location the stack mounts is not \
            on that machine. It is on this one, which is why the path looks right. Nothing was \
            started, because Docker would have made an empty directory in its place and the \
            services would have come up with nothing in them.",
        remedy: "Make the location on that machine, or point lemonfiber at one that is there: \
            lemonfiber config set DATA_ROOT <path on that machine>.",
        household: fault,
    }
    /// Raised when a path the stack mounts is not at the same path on the machine
    /// under the container lemonfiber runs in.
    ELSEWHERE_UNDERNEATH = "LIFE-7" {
        severity: Error,
        status: 500,
        since: "0.17.0",
        meaning: "lemonfiber runs in a container, and a path the stack mounts is somewhere else \
            on the machine underneath it, or not on that machine at all. Compose resolves every \
            path the stack mounts on the machine, so the engine would mount whatever the machine \
            keeps there, or make an empty directory in its place. Nothing was started; the \
            message names both paths.",
        remedy: "Mount the directory at the same path inside the container as on the machine, \
            and point lemonfiber at that path.",
        household: fault,
    }
    /// Raised when lemonfiber runs in a container that cannot reach the engine.
    NO_ENGINE_IN_HERE = "LIFE-8" {
        severity: Error,
        status: 500,
        since: "0.17.0",
        meaning: "lemonfiber runs in a container and cannot reach Docker from inside it. It \
            drives the stack through the host's Docker socket, which the templates mount at \
            /var/run/docker.sock, and nothing answered there. Nothing was started.",
        remedy: "Mount the host's Docker socket into the container at /var/run/docker.sock, as \
            the templates do.",
        household: fault,
    }
    /// Raised when the engine lemonfiber reaches from a container does not know that
    /// container.
    NOT_ON_THIS_ENGINE = "LIFE-9" {
        severity: Error,
        status: 500,
        since: "0.17.0",
        meaning: "The Docker lemonfiber reaches from its container is not the one running that \
            container: the engine has no container by its name. Which paths on the machine stand \
            behind the paths the container sees cannot be asked, so Compose would resolve them \
            somewhere nobody checked. Nothing was started.",
        remedy: "Mount the socket of the engine running this container at \
            /var/run/docker.sock.",
        household: fault,
    }
    /// Raised where a restart names an offer that is not the one a fresh look at the
    /// stack builds.
    RESTART_MOVED = "LIFE-10" {
        severity: Warning,
        status: 400,
        since: "0.18.0",
        meaning: "What was agreed to is not what a restart would restart now. A fresh look \
            names other services — one added, removed or renamed since the restart was \
            rehearsed — so nothing was restarted.",
        remedy: "Rehearse the restart again, and answer the offer it gives now.",
        household: fault,
    }
    /// Raised when a start finds a service's mount source reached through a link.
    MOUNT_LINKED = "LIFE-11" {
        severity: Error,
        status: 409,
        since: "0.18.0",
        meaning: "A directory the stack mounts into a service is reached through a link \
            beneath the project directory. The engine follows a link wherever it mounts, so the \
            service would be handed whatever the link points at on the machine. A stack \
            lemonfiber wrote has no link there, so nothing was started; the message names the \
            service and the path.",
        remedy: "Look at what put a link at the path named, take the link away, and start \
            again.",
        household: fault,
    }
    /// Raised where an `up` or a `switch` names an offer that is not the install a fresh
    /// look at the stack offers.
    OFFLINE_INSTALL_MOVED = "LIFE-12" {
        severity: Warning,
        status: 400,
        since: "0.18.0",
        meaning: "What was agreed to is not what a start would install now. A fresh look offers \
            another install of a part this build carries — one installed, run or changed since \
            the offer was made — so nothing was installed, written or started.",
        remedy: "Rehearse the start again, and answer the offer it gives now.",
        household: fault,
    }
    /// Raised where a start would install a part this build carries and nobody said yes.
    OFFLINE_INSTALL_UNANSWERED = "LIFE-13" {
        severity: Warning,
        status: 409,
        since: "0.18.0",
        meaning: "The form holds a part this build carries that this machine has never run, \
            and starting it installs that part from the build. Nobody agreed to the install, so \
            nothing of the form was written or started; the message names the part.",
        remedy: "Rehearse the start, and answer the install it offers.",
        household: fault,
    }
    /// Raised where an install a start was agreed to did not hold.
    OFFLINE_INSTALL_UNHELD = "LIFE-14" {
        severity: Error,
        status: 409,
        since: "0.18.0",
        meaning: "The install of a part this build carries did not hold, so it was put back, \
            and nothing of the form was started; the message names the part.",
        remedy: "Run lemonfiber plugin install with the part's name to see what its proofs \
            found, then start the form again.",
        household: fault,
    }
    /// Raised where a start would install a part whose install could not be read.
    OFFLINE_INSTALL_UNREAD = "LIFE-15" {
        severity: Warning,
        status: 409,
        since: "0.18.0",
        meaning: "The form holds a part this build carries that this machine has never run, \
            and its install could not be read, so no offer stands for a yes to answer. Nothing \
            was installed, written or started; the message names the part and why.",
        remedy: "Put right what stopped the read, and rehearse the start again.",
        household: fault,
    }
    /// Raised when a registry went on refusing an image for its rate limit after every run
    /// again of the start, fetch or run that pulls it.
    PULL_THROTTLED = "LIFE-16" {
        severity: Error,
        status: 503,
        since: "0.18.0",
        meaning: "A registry an image comes from refused it for its rate limit, and went on \
            refusing after lemonfiber waited and ran the command again three more times, so \
            what needed the image was not started. The message names the container engine's \
            line.",
        remedy: "Wait a few minutes for the registry's limit to pass, then run the same command \
            again.",
        household: fault,
    }
    /// Raised when a start finds a directory of the stack's own on the way to a service's
    /// mount source that is another user's.
    MOUNT_UNOWNED = "LIFE-17" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "A directory of the stack's configuration or mount tree, on the way to a \
            directory the stack mounts into a service, belongs to another user, often the one \
            the container engine runs as, which made it where lemonfiber had not. lemonfiber \
            could make nothing beside it, so nothing was started; the message names the \
            service and the directory.",
        remedy: "Hand the directory named back to the user lemonfiber runs as, then start \
            again.",
        household: fault,
    }
    /// Raised when the first start of a service the stack held back could not claim the part
    /// in front of it, and stopped it again.
    UNCLAIMED_STOPPED = "LIFE-18" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "A service the stack held back was started for the first time, and lemonfiber \
            could not claim it as soon as it answered: nobody held it still, the claim failed, or \
            it or the adapter in front of it did not answer in time. A part nobody holds answers \
            whoever on the network registers first, so it was stopped again, and every value the \
            operator gave was kept. The message names the service, its \
            adapter and why.",
        remedy: "Put right what the message names, then start a form that holds it again: that \
            start claims it again.",
        household: fault,
    }
    /// Raised when a part lemonfiber could not claim is still running because stopping it
    /// again failed too.
    UNCLAIMED_RUNNING = "LIFE-19" {
        severity: Error,
        status: 500,
        since: "0.20.0",
        meaning: "lemonfiber could not claim a part it started or claimed, and stopping it again \
            failed too, so it is still running with nobody holding it. A part nobody holds \
            answers whoever on the network registers first. The message names the service, its \
            adapter, why it could not be claimed and why it could not be stopped.",
        remedy: "Stop the service named yourself, put right what stopped the claim, then start a \
            form that holds it again: that start claims it again.",
        household: fault,
    }
    /// Raised when a restart reaches a service waiting for one whose container was never
    /// created.
    RESTART_UNMET = "LIFE-20" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "The project gives a service a companion it runs with and waits for, and no \
            container of that companion was created yet, as after an update and before the first \
            start. The container engine would stop part of the way through such a restart, so \
            nothing was restarted. The message names each service and what it waits for.",
        remedy: "Run lemonfiber up, which creates what is missing, then restart again.",
        household: fault,
    }
    /// Raised when the file that says a run is working on the stack can be neither made nor
    /// taken away.
    UNCLAIMABLE = "LIFE-21" {
        severity: Error,
        status: 500,
        since: "0.20.0",
        meaning: "lemonfiber writes a file beside its settings while it works on the stack, so \
            that no two runs do at once, and it could not write or remove that file. No other \
            run is in the way, and nothing was done. The message names the directory and what \
            the machine said about it.",
        remedy: "Let the account lemonfiber runs as write to the directory named, then run this \
            again.",
        household: fault,
    }
    /// Raised when a service that runs on a schedule was still running once an operation that
    /// stops the stack for its files had waited for it.
    RUN_STILL_GOING = "LIFE-22" {
        severity: Warning,
        status: 409,
        since: "0.20.0",
        meaning: "A service that runs on a schedule was still running. A stop of the stack does \
            not stop such a run, and it may be writing files the operation would copy or \
            replace, so the operation waited for it, and then stopped nothing and changed \
            nothing. The message names the service.",
        remedy: "Try again once the run has ended. lemonfiber status says whether it has.",
        household: fault,
    }
    /// Raised when an act told to wait for the downloads ended its wait on a client that did
    /// not say what it is downloading.
    CLIENT_SILENT = "LIFE-23" {
        severity: Warning,
        status: 409,
        since: "0.20.0",
        meaning: "An act was told to wait until nothing is downloading, and a download client \
            that runs did not say what it is downloading for five minutes in a row: it did not \
            answer, answered without saying it, or could not be asked. Whether anything is \
            downloading there cannot be told. The act stopped nothing and changed nothing. \
            The message names the client and which of the three it was.",
        remedy: "See why the client does not say, then wait again; or go ahead without \
            waiting, which interrupts whatever is downloading there.",
        household: fault,
    }
}
