import sys


def main() -> int:
    print("FormRig MCP arrives in a later version", file=sys.stderr, flush=True)
    return 2


if __name__ == "__main__":
    sys.exit(main())
