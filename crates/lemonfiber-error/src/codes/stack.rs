codes! {
    /// Raised when a stack directory holds no readable manifest.
    STACK_UNREADABLE = "STACK-1" {
        severity: Error,
        status: 500,
        leaves: Validation,
        since: "0.1.0",
        meaning: "No readable manifest was found where a stack was expected. A stack directory \
            holds a stack.toml describing its services.",
        remedy: "Point at a directory containing stack.toml, with lemonfiber --stack-dir \
            <path>.",
        household: fault,
    }
    /// Raised when a manifest is readable and this build cannot use it.
    STACK_UNUSABLE = "STACK-2" {
        severity: Error,
        status: 500,
        since: "0.1.0",
        meaning: "The manifest is readable and was written for a different version of \
            lemonfiber.",
        remedy: "Update lemonfiber, or point at a stack this version reads.",
        household: fault,
    }
    /// Raised when lemonfiber has nowhere to write the stack.
    STACK_NOT_SET_UP = "STACK-4" {
        severity: Error,
        status: 500,
        since: "0.1.0",
        meaning: "There is nowhere to write the stack, because no location has been chosen.",
        remedy: "Run lemonfiber setup.",
        household: fault,
    }
    /// Raised when the stack could not be written to disk.
    STACK_NOT_WRITTEN = "STACK-5" {
        severity: Error,
        status: 500,
        since: "0.1.0",
        meaning: "The stack could not be written to disk, so nothing can start. Usually a \
            permission problem or a full disk.",
        remedy: "Check the location is writable and has space.",
        household: fault,
    }
    /// Raised when a manifest parses and breaks the contract.
    STACK_INVALID = "STACK-6" {
        severity: Error,
        status: 500,
        leaves: Validation,
        since: "0.1.0",
        meaning: "The manifest parses and contradicts itself: it says things about itself that \
            cannot all be true.",
        remedy: "Fix the faults listed under the message. All of them were found in one pass.",
        household: fault,
    }
    /// Raised when a manifest is not TOML at all.
    STACK_MALFORMED = "STACK-7" {
        severity: Error,
        status: 500,
        leaves: Validation,
        since: "0.14.0",
        meaning: "The file is not written in the format a stack.toml uses, so nothing in it \
            has been read. The message names the line the reader stopped on.",
        remedy: "Fix the file at the line the message names.",
        household: fault,
    }
    /// Raised when a manifest declares names this build does not know.
    STACK_UNRECOGNISED = "STACK-8" {
        severity: Error,
        status: 500,
        leaves: Validation,
        since: "0.14.0",
        meaning: "The file is well formed and declares things in words this version of \
            lemonfiber has no meaning for — usually a stack from a newer lemonfiber, or one with \
            something of its own added. Starting it would quietly leave out whatever was named.",
        remedy: "Update lemonfiber, or change the named declarations to ones it knows. Every one \
            of them is listed, found in a single pass.",
        household: fault,
    }
    /// Raised when a stack names a newer lemonfiber than the one running.
    STACK_NEEDS_NEWER = "STACK-9" {
        severity: Error,
        status: 500,
        since: "0.17.0",
        meaning: "The stack names the oldest lemonfiber it works with, and the one running is \
            older. It relies on something this version cannot do, so nothing in it is started \
            rather than started in part. The message names both versions.",
        remedy: "Update lemonfiber to the version named, with lemonfiber update self. Or point \
            at a stack this version runs, with lemonfiber --stack-dir <path>.",
        household: fault,
    }
    /// Raised when a manifest's files are not laid out as the contract says.
    STACK_UNASSEMBLED = "STACK-10" {
        severity: Error,
        status: 500,
        leaves: Validation,
        since: "0.18.0",
        meaning: "The stack's manifest files are not laid out as a stack is: a stack.toml \
            whose include list names one file per service under services/, each describing \
            one service. Which services the stack holds cannot be told, so nothing in it was \
            started. A stack that keeps every service in stack.toml itself is refused this \
            way.",
        remedy: "Fix the files named under the message. All of them were found in one pass.",
        household: fault,
    }
    /// Raised when a change would write over a generated project the operator has edited.
    PROJECT_EDITED = "STACK-11" {
        severity: Error,
        status: 409,
        since: "0.18.0",
        meaning: "The project lemonfiber generates no longer holds what lemonfiber last wrote \
            there: somebody edited it. A change that has to write the project again would \
            discard that edit, so nothing was changed. The message names the file.",
        remedy: "Move the edit into overlay.yml in lemonfiber's configuration directory, which \
            is merged over the project and kept, then run lemonfiber reset to put the project \
            back and make the change again.",
        household: fault,
    }
    /// Raised when a service's state kept in a volume could not be copied into its mount
    /// tree before the service first starts from there.
    VOLUME_NOT_COPIED = "STACK-12" {
        severity: Error,
        status: 500,
        since: "0.18.0",
        meaning: "A service kept its state in a volume the container engine holds, and from \
            now on it keeps it in its own directory. The state could not be copied there, so \
            nothing was started: starting it now would start it on nothing and its old state \
            would never be read again. The volume is as it was.",
        remedy: "Check the container engine is running and the project directory can be \
            written, then start again. The message names the volume and the directory.",
        household: fault,
    }
    /// Raised where the offer a reset answers is not the one a reading of it makes now.
    RESET_MOVED = "STACK-13" {
        severity: Error,
        status: 400,
        since: "0.18.0",
        meaning: "That agreement was given for a different reading of what a reset would \
            revert: since it was read, an edit or a connection changed. Agreeing to it now \
            would be agreeing to lose something nobody read, so nothing was reverted; the \
            message names what moved.",
        remedy: "Read what a reset would revert again, and answer the name it prints.",
        household: fault,
    }
    /// Raised where the certificate a service declares could not be made or read before it
    /// starts.
    CERTIFICATE_NOT_MADE = "STACK-14" {
        severity: Error,
        status: 500,
        since: "0.18.0",
        meaning: "A service declares a certificate lemonfiber makes for it before it starts, \
            and that certificate could not be made, or what is kept in its place is not a \
            certificate and its key, or only one of the two is there. Starting the service \
            would start it without the certificate it serves with, so nothing was started.",
        remedy: "The message names the service and the file. Where only one of the two is \
            there, or either is not what it should be, move both aside and start again, and \
            lemonfiber makes a new pair.",
        household: fault,
    }
    /// Raised where a start names a service that runs only in a closed network and cannot be
    /// held to one.
    SERVICE_UNFENCED = "STACK-15" {
        severity: Error,
        status: 409,
        since: "0.18.0",
        meaning: "The service declares itself fenced or held inside the stack, or is \
            confined and publishes a port: it runs \
            inside a fence lemonfiber writes beside it, which refuses every connection it opens \
            to a private address or to the host, or, holding it inside the stack, to anything \
            outside the stack's own networks. No fence can be written for it here, so it was \
            not started: starting it unfenced would let it reach what its fence refuses. Or it \
            runs inside another service's network, a fence's or a VPN guard's, and the program \
            that holds it back until that network is closed could not be put ahead of its own \
            start, or its image leads something mounted in it over that program.",
        remedy: "The message names why. Where the engine's host was not asked its addresses, \
            check the container engine is running and can fetch the fence's image and the \
            service's own, then start again. Where the fence's image is too old, lemonfiber \
            update self brings a newer one. Where its image leads something over that program, \
            remove the plugin, or ask whoever made it for an image without that link.",
        household: fault,
    }
    /// Raised where a network of the project could not be listed, created or taken away
    /// before a start.
    NETWORK_NOT_MADE = "STACK-16" {
        severity: Error,
        status: 500,
        since: "0.18.0",
        meaning: "lemonfiber creates every network of the project through the container \
            engine before a start, and keeps one the engine already holds in the shape the \
            project gives it. A network could not be listed, created, or taken away to be \
            created again in that shape, so nothing was started: a service started now would \
            start on a network the project does not describe, or on none.",
        remedy: "Check the container engine is running, then start again. The message names \
            the network and why.",
        household: fault,
    }
    /// Raised where a container a start creates again could not be taken away first, or an
    /// image the start needs could not be fetched before that.
    CONTAINER_NOT_RENEWED = "STACK-17" {
        severity: Error,
        status: 500,
        since: "0.18.0",
        meaning: "lemonfiber decides which containers a start creates again, fetches each image \
            the start needs that is not here, and only then takes each of them away, so the \
            program running the project creates it from the project as written. Where an image \
            could not be fetched, every container is as it was. Where one could not be taken \
            away, nothing was started: starting now would leave it running as it was created, \
            outside the fence or on the image the project no longer names.",
        remedy: "Check the container engine is running and the image's registry can be reached, \
            then start again. The message names the services and why.",
        household: fault,
    }
    /// Raised where a start names a service declaring egress no egress can be written for.
    SERVICE_UNEGRESSED = "STACK-18" {
        severity: Error,
        status: 409,
        since: "0.19.2",
        meaning: "The service declares egress: it reaches outside the machine only through \
            an egress lemonfiber writes beside it, which carries it to the hosts it names and \
            to no other, and it is given no route off the host of its own. No egress can be \
            written for it here, so it was not started: it would start unable to reach what it \
            needs.",
        remedy: "The message names why. Where this build's bundle pins no egress image, \
            update lemonfiber to a release whose bundle pins one; where another service holds \
            the egress's name, remove that service, then start again.",
        household: fault,
    }
    /// Raised where a start or a restart names a service held back until a proof owed it
    /// holds.
    SERVICE_OWED = "STACK-19" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "The service is held back: a proof its plugin owes was asked of it and did \
            not hold. It is started only by an act that gives what it waits for or changes what \
            it reads, which asks every proof owed it and stops it again where one does not hold, \
            so it was not started.",
        remedy: "The message names the service. Give it what it waits for with lemonfiber \
            settings secret, or change what it reads with lemonfiber settings set: either starts \
            it and asks every proof owed it again.",
        household: fault,
    }
    /// Raised where a household member's act needs a service a mark is on, stopped again or
    /// left running because a proof owed it did not hold.
    SERVICE_MARKED = "STACK-20" {
        severity: Error,
        status: 503,
        since: "0.20.0",
        meaning: "A proof owed the service was asked by the act that started it and did not \
            hold, so the service was stopped again, or left running where it could not be \
            stopped, and it is marked until those proofs are asked again and hold. A household \
            member is told that an act of theirs it serves is not working right now.",
        remedy: "Run lemonfiber status, which names the service, each proof that did not hold \
            and what it came to. Give it what it waits for with lemonfiber settings secret, or \
            change what it reads with lemonfiber settings set: either starts it and asks every \
            proof owed it again.",
        household: fault,
    }
    /// Raised where a start or a restart names a service held back until the operator gives
    /// what it needs to start.
    SERVICE_WAITING = "STACK-21" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "The service is held back: it waits for a setting or a secret only the operator \
            gives, or runs through or beside a service that does, and lemonfiber starts it only \
            once it has them, so it was not started. The message names the service and everything \
            it waits for, never by value.",
        remedy: "Give it what it waits for with lemonfiber settings set or lemonfiber settings \
            secret: that starts it where a form holding it runs, and the next start of such a form \
            starts it otherwise.",
        household: fault,
    }
    /// Raised where a start would run services behind a fence and the engine was not shown to
    /// hold its rules.
    FENCE_UNHELD = "STACK-22" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "Services the start would run have a fence of firewall rules around them, and \
            the engine's containers cannot hold those rules, or could not be asked. The \
            start would have installed a part, or left out a service that is already \
            here, so nothing was changed, and what runs keeps running. The message names \
            the services and why.",
        remedy: "Where the engine could not be asked, check it is running and can fetch the \
            fence's image, then start again. Where its containers cannot hold the rules, \
            move the stack to an engine on a system with nftables; until then what runs \
            here keeps running, and lemonfiber up changes nothing.",
        household: fault,
    }
    /// Raised where the project lemonfiber would write for Docker is none Compose reads.
    PROJECT_UNREADABLE = "STACK-23" {
        severity: Error,
        status: 500,
        leaves: Validation,
        since: "0.20.0",
        meaning: "lemonfiber writes one project file for Docker, from the stack and every plugin \
            installed here. In the one it would write now a service stands twice, or it does not \
            read, so Docker would refuse the whole of it. Nothing was written, and what runs \
            keeps running. The message names what stands twice.",
        remedy: "Run lemonfiber plugin installed to see which plugin brings the service named, \
            and remove that plugin with lemonfiber plugin remove. Where it is a part of \
            lemonfiber itself, go back to the version that ran before.",
        household: fault,
    }
    /// Raised where a service the project places behind a fence runs outside it.
    OUTSIDE_FENCE = "STACK-24" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "These services have a fence of firewall rules around them, and each still \
            runs as it did before it had one, or its fence stopped. It works, and nothing \
            keeps it from reaching the rest of your network. A start of one service leaves the \
            others as they run, so they stay like this until the whole stack is started.",
        remedy: "Run lemonfiber up, which creates each of them again behind its fence.",
        household: fault,
    }
    /// Raised where the engine holds a container of the project of a service nothing
    /// declares.
    LEFT_OVER = "STACK-25" {
        severity: Warning,
        status: 409,
        since: "0.20.0",
        meaning: "The container engine still holds a container of a service this stack no \
            longer has, such as one a newer version left out. lemonfiber does not remove it, \
            because it may hold something you want to keep.",
        remedy: "Look whether you still need what it holds, then remove it with the command \
            named beside it.",
        household: fault,
    }
    /// Raised where a service running in another's network was left in one that is gone.
    LEFT_BEHIND = "STACK-26" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "Each of these services runs in the network of another, and that other was \
            started again, after a crash for one, without them. They still run, on a network \
            that is gone: they reach nothing and nothing reaches them. Nothing leaks. The \
            message names each and whose network it lost.",
        remedy: "Run lemonfiber up, which starts each of them again in the network they belong \
            in.",
        household: fault,
    }
    /// Raised where a VPN guard was started and its last rules were not shown to stand.
    GUARD_UNCLOSED = "STACK-29" {
        severity: Error,
        status: 502,
        since: "0.20.0",
        meaning: "The VPN guard runs, and the last firewall rules lemonfiber hands it in a \
            file were not shown to be in force. Until they are, its network stays closed, or a \
            program inside it could look names up outside the tunnel. So nothing inside it is \
            started, and nothing leaked.",
        remedy: "Read what the guard said with lemonfiber logs, which often names a rule it \
            could not run, then start again.",
        household: fault,
    }
    /// Raised where services inside another's network are not started, or did not come back.
    GUARD_AWAITED = "STACK-30" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "Each of these services runs in the network of another, such as the one that \
            holds the VPN. Those that wait are held back until that network is closed to \
            everything but what may leave it. Those that are down stopped while it was \
            restarting, and the container engine did not bring them back. Nothing leaks.",
        remedy: "Look whether the service whose network they run in is up, then run lemonfiber \
            up, which starts each of them.",
        household: fault,
    }
    /// Raised where a VPN guard's network is not closed from its first moment.
    GUARD_ALONE = "STACK-31" {
        severity: Warning,
        status: 409,
        since: "0.20.0",
        meaning: "The network of this VPN guard is not closed from its first moment, but once \
            the guard has closed it itself. Each service lemonfiber runs inside it is held back \
            until then, so none of them goes past the tunnel. A container you put in that network \
            yourself is not, and can reach the internet past the VPN until then.",
        remedy: "Nothing has to be done. An engine or a kernel that takes the second lock, or a \
            guard whose plugin names where it reads its last rules, adds it at the next \
            lemonfiber up.",
        household: fault,
    }
    /// Raised where a resolver on this machine answers what a VPN guard's network can ask it.
    GUARD_OVERHEARD = "STACK-32" {
        severity: Warning,
        status: 409,
        since: "0.20.0",
        meaning: "While a VPN guard starts, nothing in its network reaches beyond this machine, but \
            the machine itself can be reached. A resolver that runs on it, such as Pi-hole, answers \
            there and asks the names on outside the VPN. The services lemonfiber runs in that \
            network start only after the guard has closed it, so none of them asks it anything.",
        remedy: "Nothing has to be done for the services lemonfiber runs. If you put a container of \
            your own in that network, start it only once the guard is healthy.",
        household: fault,
    }
}
