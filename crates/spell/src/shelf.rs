use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

const HOME: &str = "https://raw.githubusercontent.com/LibreOffice/dictionaries/79195b017e6d70151337856c59e7d13d311d6630";
const PAGE: &str = "https://github.com/LibreOffice/dictionaries/tree/79195b017e6d70151337856c59e7d13d311d6630";

pub struct Listed {
    pub code: &'static str,
    path: &'static str,
    pub rules: (u64, &'static str),
    pub words: (u64, &'static str),
}

pub const LIST: &[Listed] = &[
    Listed {
        code: "de-DE",
        path: "de/de_DE_frami",
        rules: (19_067, "646bf3333ac69c23e9d794533ee5241d6f755c359e8fe10a648f87613743d594"),
        words: (4_356_903, "4ca3c958b0e5545910999bc246f668840bf8ede3df8e5e6790d05edd5a586c38"),
    },
    Listed {
        code: "de-AT",
        path: "de/de_AT_frami",
        rules: (19_068, "8b428f6215e36e145626e3d150cd0ffe273e1ad9a9ec0a1bbd31ee468ee39edc"),
        words: (4_359_309, "d821e0a5a029b66df696c982a4cd55eb792139c33716ccbde364941db2448cbb"),
    },
    Listed {
        code: "de-CH",
        path: "de/de_CH_frami",
        rules: (19_068, "d86884be4c3f07e5e08057884856feabf2872b4e2f90a587a11376082bc4126b"),
        words: (4_358_308, "80a4df38cdc3e16d2f042f8eba4a99668ab9c075662e4262c62f8bba46c7bd16"),
    },
    Listed {
        code: "en-GB",
        path: "en/en_GB",
        rules: (44_158, "0fd6ed120ef28957847d98ba5149b117e27116cf81b5aa36208453f6755a36fd"),
        words: (1_230_571, "04e90f34f5263bf26780e9c4a442e9ad16584e227af49ddd1b3b21b01df5b29c"),
    },
    Listed {
        code: "en-US",
        path: "en/en_US",
        rules: (3_205, "e746c882dd6f303c2c46e7452804b9201115a6942cfeb15f18f8edf774d2e24e"),
        words: (551_762, "f0b1a234bd178bdd01875b2a392a9647f888b8fe879f79c52aae62c2759b3647"),
    },
    Listed {
        code: "fr-FR",
        path: "fr_FR/dictionaries/fr",
        rules: (199_870, "c176610cd5dc4846806a65ddd029f422d87978bf58f224aa44222662a16a2de5"),
        words: (1_236_490, "b78a868e31dd6e373b6c3217969afb898a9acde828a5e7ef97308da42218c88c"),
    },
    Listed {
        code: "es-ES",
        path: "es/es_ES",
        rules: (169_202, "e73a9bf8e1383f4986a5dc9e2fbed49371c0c61f511c626d15586bd433c1cad9"),
        words: (715_989, "6975dddec3d5d2c676069537bc67b4b5f786c65c5d4cf6703a82acf779ac9ec1"),
    },
    Listed {
        code: "it-IT",
        path: "it_IT/it_IT",
        rules: (70_054, "951afaa19272f13555b8823e8bcf9ccf78f8fe1a07835bdfb912ab3e4d537c2b"),
        words: (1_295_083, "bae1e3501dcd2a923669592493b3fde6c02aae7c7aab83bf5e5b49077e73dd64"),
    },
    Listed {
        code: "nl-NL",
        path: "nl_NL/nl_NL",
        rules: (46_557, "f0233d4f721f4661cf5f4d05ed2739549322bf3b6b66764b55a38257e1e16e6f"),
        words: (2_488_246, "bc28af45307700a9927ad5719184da44dfd7eed4f707b8c1477f6d8a21b586a6"),
    },
    Listed {
        code: "pl-PL",
        path: "pl_PL/pl_PL",
        rules: (257_542, "82973651651aa930335c865b339b98db376ca3dbf3a661b70b9eeb71fdf41dca"),
        words: (5_252_096, "c0848440599eb88e5aca500418d5f389e562ec2c157b63dbe39d354658ffba49"),
    },
    Listed {
        code: "pt-PT",
        path: "pt_PT/pt_PT",
        rules: (95_089, "975a209fcc892cb382fa5f34a28c391a39668661ce373ae071287809c5fcae24"),
        words: (1_485_977, "e29ba2d7aa8a2ad43e9cb46ac6473064b661545c87002aea90e18899d98d3cc9"),
    },
    Listed {
        code: "pt-BR",
        path: "pt_BR/pt_BR",
        rules: (979_792, "21d8ad2a769a60e17e2b5ea4ef11d4d593a58b9e2a82d642ef82d6a4c5523865"),
        words: (4_477_695, "a38bfb26b68ece2834e79fe83e48d5792652970ace12db89d1b9674bf9933183"),
    },
    Listed {
        code: "sv-SE",
        path: "sv_SE/dictionaries/sv_SE",
        rules: (18_582, "97fc1a3cd998f62ba48366ac13398b919a17e991cb69115fa60bb861093406b9"),
        words: (3_938_932, "bd44b19cd8c061fb1d2504dc676adc3a68d41a866c99d10c8163fc396049fcad"),
    },
    Listed {
        code: "nb-NO",
        path: "no/nb_NO",
        rules: (17_382, "b9e828538222b3580d8adb4660d5bae9bc1fbe42e7c21fd3e01970efed96b4f8"),
        words: (9_336_265, "aadaf9ea6b437b4edada54a2084e1c8dc00029addc6dfb4e15637f8e798dacc1"),
    },
    Listed {
        code: "cs-CZ",
        path: "cs_CZ/cs_CZ",
        rules: (111_575, "7ecb20620ecd46ebd9c36f3f33e69dd4eda385cba5b2bb4e6bc396d910e297f7"),
        words: (3_656_362, "d8e8c88c006fdae72dac8c85df11b0c99a773e05a4ab0fcbe92244876668ca74"),
    },
    Listed {
        code: "hu-HU",
        path: "hu_HU/hu_HU",
        rules: (2_316_267, "f3a2748dd535cfde2142ab17d0f7f8e4787b03fb25a60829c69ac8d493db4802"),
        words: (1_786_144, "97293d670ad4a3b8e7eebef7e25c6e8e939b914c64b6b4672b2bf416b768f990"),
    },
    Listed {
        code: "ro-RO",
        path: "ro/ro_RO",
        rules: (55_195, "0c83a02f0ac5202c068e60e1aef5ce99e13d7f6c92ae8e68ca8b9e06829edfd1"),
        words: (2_202_394, "c26a9356f598a0ae89e7be650f6bdd9ba70acce66b41d7ab14c0c68639b6ed33"),
    },
    Listed {
        code: "hr-HR",
        path: "hr_HR/hr_HR",
        rules: (95_802, "b33461b41ec30851f901af70dc44a2be6d3ad90196ff2d5b01e60695d8182465"),
        words: (731_819, "9c517653968a69389ee240b658b12c9db3ea00ce5415086ab76ade5a725e469d"),
    },
    Listed {
        code: "uk-UA",
        path: "uk_UA/uk_UA",
        rules: (211_759, "2219dd15e9802adebc45722c60943b1472640260491af38dd3e43b07e75585e6"),
        words: (8_919_324, "2e5a9e67be63bdb089b3459addb5d71113319d13768e277bcae20f3cc1ad5a93"),
    },
    Listed {
        code: "ru-RU",
        path: "ru_RU/ru_RU",
        rules: (71_236, "38ce7d4af78e211e9bafe4bf7e3d6a2c420591136cb738ec6648f8fdf6524cd7"),
        words: (3_473_191, "f6047416a0204adbecf3a451b874ec8a97ee37e2cbc714466ef04d8dbcc0d6fc"),
    },
    Listed {
        code: "el-GR",
        path: "el_GR/el_GR",
        rules: (15_647, "868dfe13ad7d34251915a745e44d38542831463d56e60732ba3a5bc1dcca582a"),
        words: (10_125_390, "e5b9b9c2cf05bbc59e03fe302b462dae85968f822f4fc219a8ed2879d6943720"),
    },
];

impl Listed {
    pub fn links(&self) -> [String; 2] {
        ["aff", "dic"].map(|ending| format!("{HOME}/{}.{ending}", self.path))
    }

    pub fn page(&self) -> String {
        format!("{PAGE}/{}", self.path.split('/').next().unwrap_or_default())
    }

    pub fn size(&self) -> u64 {
        self.rules.0 + self.words.0
    }
}

pub fn files(folder: &Path, code: &str) -> [PathBuf; 2] {
    ["aff", "dic"].map(|ending| folder.join(format!("{code}.{ending}")))
}

pub fn have(folder: &Path, code: &str) -> bool {
    files(folder, code).iter().all(|file| file.is_file())
}

pub fn keep(folder: &Path, code: &str, loaded: &[PathBuf; 2]) -> Result<()> {
    crate::hunspell::Book::open(&loaded[0], &loaded[1])?;
    for (from, to) in loaded.iter().zip(files(folder, code)) {
        std::fs::rename(from, &to).with_context(|| to.display().to_string())?;
    }
    Ok(())
}

pub fn drop_book(folder: &Path, code: &str) -> Result<()> {
    files(folder, code).iter().filter(|file| file.is_file()).try_for_each(|file| std::fs::remove_file(file).map_err(Into::into))
}
