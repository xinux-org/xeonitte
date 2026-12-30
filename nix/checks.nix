{
  inputs,
  pkgs,
  ...
}:
pkgs.testers.runNixOSTest {
  name = "Xeonitte module.nix syntax check";

  nodes.machine =
    { ... }:
    {
      imports = [
        inputs.self.nixosModules.xeonitte
      ];

      xeonitte.enable = true;
    };

  node = {
    pkgsReadOnly = false;
    specialArgs = { inherit inputs; };
  };

  testScript = ''
    machine.start()
    machine.wait_for_unit("multi-user.target")
    machine.succeed("uname -a")
    machine.succeed("which xeonitte")
  '';
}
