import UIKit

final class PhoneViewController: UIViewController {
    private let stage = UIView()
    private let banner = UILabel()
    private let stats = UILabel()
    private let nextButton = UIButton(configuration: .filled())

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = .black
        banner.text = "Playing on external display"
        banner.textColor = .white
        banner.font = .preferredFont(forTextStyle: .title2)
        banner.textAlignment = .center
        banner.isHidden = true
        stats.numberOfLines = 0
        stats.textColor = .white
        stats.font = .monospacedSystemFont(ofSize: 12, weight: .regular)
        stats.backgroundColor = UIColor.black.withAlphaComponent(0.5)
        nextButton.configuration?.title = "Next preset"
        nextButton.addAction(UIAction { _ in Viz.shared.next() }, for: .touchUpInside)

        for v in [stage, banner, stats, nextButton] as [UIView] {
            v.translatesAutoresizingMaskIntoConstraints = false
            view.addSubview(v)
        }
        let safe = view.safeAreaLayoutGuide
        NSLayoutConstraint.activate([
            stage.topAnchor.constraint(equalTo: view.topAnchor),
            stage.bottomAnchor.constraint(equalTo: view.bottomAnchor),
            stage.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            stage.trailingAnchor.constraint(equalTo: view.trailingAnchor),
            banner.centerYAnchor.constraint(equalTo: safe.centerYAnchor, constant: -80),
            banner.leadingAnchor.constraint(equalTo: safe.leadingAnchor, constant: 16),
            banner.trailingAnchor.constraint(equalTo: safe.trailingAnchor, constant: -16),
            stats.leadingAnchor.constraint(equalTo: safe.leadingAnchor, constant: 12),
            stats.trailingAnchor.constraint(lessThanOrEqualTo: safe.trailingAnchor, constant: -12),
            stats.bottomAnchor.constraint(equalTo: nextButton.topAnchor, constant: -12),
            nextButton.centerXAnchor.constraint(equalTo: safe.centerXAnchor),
            nextButton.bottomAnchor.constraint(equalTo: safe.bottomAnchor, constant: -16),
        ])

        Viz.shared.onStats = { [weak self] text in self?.stats.text = text }
        Viz.shared.onExternal = { [weak self] external in self?.banner.isHidden = !external }
        Viz.shared.home = stage
        Viz.shared.show(on: stage, external: false)
    }
}
